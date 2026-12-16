"""Windows x64 baseline. Use the packaged, instrumented velocity_cef.exe."""
import argparse
import hashlib
import http.server
import json
import math
from pathlib import Path
import platform
import statistics
import tempfile
import threading
import time

import psutil

ROOT = Path(__file__).resolve().parents[1]


def summary(values):
    ordered = sorted(values)
    return dict(n=len(values), median=statistics.median(values),
                p95=ordered[math.ceil(.95 * len(values)) - 1],
                p99=ordered[math.ceil(.99 * len(values)) - 1], peak=max(values))


def measure(root, previous, now):
    totals = dict(private_bytes=0, working_set_bytes=0, renderers=0, processes=0, missed=0, unknown_type=0)
    current = {}
    cpu = 0.
    for proc in [root, *root.children(recursive=True)]:
        try:
            with proc.oneshot():
                key = (proc.pid, proc.create_time())
                mem = proc.memory_info()
                times = proc.cpu_times()
                try:
                    renderer = '--type=renderer' in proc.cmdline()
                except psutil.Error:
                    totals['unknown_type'] += 1
                    renderer = False
                private = mem.private
        except psutil.Error:
            totals['missed'] += 1
            continue
        totals['processes'] += 1
        totals['renderers'] += int(renderer)
        totals['private_bytes'] += private
        totals['working_set_bytes'] += mem.rss
        seconds = times.user + times.system
        current[key] = seconds
        if previous:
            before = previous[1].get(key)
            if before is not None:
                cpu += max(0., seconds - before)
    totals['cpu_one_core_percent'] = 100 * cpu / (now - previous[0]) if previous else None
    return totals, (now, current)


def sample(root, stop, row):
    previous = None
    start = time.monotonic()
    try:
        while True:
            now = time.monotonic()
            data, previous = measure(root, previous, now)
            row['samples'].append(dict(data, phase=row['phase'], t=now-start))
            if stop.wait(1):
                return
    except Exception as exc:
        row['sampling_error'] = str(exc)


def trace(directory, stage):
    rows = [json.loads(line) for line in (directory/'startup.jsonl').read_text().splitlines()]
    return next(item for item in rows if item['stage'] == stage)


def exercise(b, row, urls, wait):
    def counters():
        return wait(lambda: b.state()['diagnostics'])

    def phase(name):
        row['phase'] = name
        row['checkpoints'][name] = counters()

    phase('load')
    for index, url in enumerate(urls):
        b.command('select', index=index)
        page = b.page(url)
        wait(lambda: page.js('window.fixtureReady===true'))
    wait(lambda: b.state()['resident_views'] == 24)
    time.sleep(2)
    phase('switch')
    durations = []
    last = counters()
    for i in range(100):
        state = b.command('select', index=i % 24)
        current = state['diagnostics']
        if current['activation_count'] != last['activation_count'] + 1:
            raise RuntimeError('Unexpected activation count')
        durations.append(current['activation_last_us'])
        last = current
    row['activate_us'] = summary(durations)
    row['activate_samples_us'] = durations
    time.sleep(2)  # Include the delayed save after the final selection.
    page = b.page(urls[3])
    for name in ('unique_titles', 'repeated_titles'):
        phase(name)
        for i in range(100):
            title = f'{name}-{i if name == "unique_titles" else i // 10}'
            page.js('document.title=' + json.dumps(title))
            wait(lambda: b.state()['tabs'][3]['title'] == title)
        time.sleep(1)
    phase('cycles')
    for i in range(200):
        url = urls[0] + f'&cycle={i}'
        b.command('new_tab', url=url)
        wait(lambda: b.state()['resident_views'] == 25)
        page = b.page(url)
        wait(lambda: page.js('window.fixtureReady===true'))
        page.ws.close()
        b.connections = {k: v for k, v in b.connections.items() if v is not page}
        b.command('close_tab')
        wait(lambda: len(b.state()['tabs']) == 24)
        row['cycles_completed'] = i + 1
    phase('idle')
    start = time.monotonic()
    for _ in range(60):
        if b.process.poll() is not None:
            raise RuntimeError('Browser exited during idle')
        time.sleep(10)
    if b.process.poll() is not None:
        raise RuntimeError('Browser exited during idle')
    row['idle_seconds'] = time.monotonic() - start
    phase('finish')
    points = list(row['checkpoints'].items())
    row['deltas'] = {name: {key: end[key]-value for key, value in begin.items()
                           if key.endswith(('_count', '_sent', '_received'))
                           and not key.startswith(('media_pending', 'media_sessions'))}
                     for (name, begin), (_, end) in zip(points, points[1:])}


def run(app, folder, n, origin, row):
    from performance_check import Browser, wait
    profile = folder/'profile'
    profile.mkdir(parents=True)
    urls = [f'{origin}/workload?tab={i}' for i in range(n)]
    tabs = [dict(url=u, title=f'Tab {i}', pinned=i < min(2, n)) for i, u in enumerate(urls)]
    (profile/'session.json').write_text(json.dumps(dict(
        version=1, engine='google', active=n-1, tabs=tabs)), encoding='utf-8')
    directory = folder/'run'
    b = Browser(app, directory, profile, extra_args=('--velocity-diagnostics=1',))
    stop = threading.Event()
    worker = None
    try:
        b.start()
        state = b.state()
        if len(state['tabs']) != n or state['resident_views'] != 1 or 'diagnostics' not in state:
            raise RuntimeError('Expected instrumented browser and one restored view')
        if b.targets()[0]['url'] != urls[-1]:
            raise RuntimeError('Unexpected selected tab')
        ready = trace(directory, 'window_ready')
        row['restore_ms'] = ready['elapsed_ms'] - trace(directory, 'controls_created')['elapsed_ms']
        row['startup_counts'] = ready['counters']
        if n == 24:
            worker = threading.Thread(target=sample, args=(psutil.Process(b.process.pid), stop, row))
            worker.start()
            exercise(b, row, urls, wait)
    finally:
        stop.set()
        if worker:
            worker.join()
        b.close()
    if b.process.returncode or 'sampling_error' in row:
        raise RuntimeError('Browser or sampling failed')
    final = trace(directory, 'shutdown_complete')['counters']
    row['shutdown_counts'] = final
    row['shell_balanced'] = final['shell_created_count'] == final['shell_drop_count'] > 0
    row['startup'] = [json.loads(x) for x in (directory/'startup.jsonl').read_text().splitlines()]
    if n == 24:
        row['process_stats'] = {}
        for phase in row['checkpoints']:
            rows = [x for x in row['samples'] if x['phase'] == phase]
            if rows:
                row['process_stats'][phase] = {
                    k: summary([x[k] for x in rows if x[k] is not None])
                    for k in ('private_bytes','working_set_bytes','renderers','cpu_one_core_percent')
                    if any(x[k] is not None for x in rows)}
        if len(row['samples']) < 2 or not any(x['renderers'] for x in row['samples']):
            raise RuntimeError('No usable renderer measurements')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--app', required=True, type=Path)
    parser.add_argument('--output', type=Path, default=ROOT/'validation/results/baseline-0.19.3.json')
    args = parser.parse_args()
    if platform.system() != 'Windows' or not args.app.is_file():
        parser.error('A packaged Windows browser and Windows host are required')
    if args.output.exists():
        parser.error('Choose a new output path to preserve the baseline')
    from performance_check import Handler, WORKLOAD
    args.output.parent.mkdir(parents=True, exist_ok=True)
    result = dict(complete=False, runs=[], os=platform.platform(), psutil=psutil.__version__,
                  logical_cpus=psutil.cpu_count(), ram_bytes=psutil.virtual_memory().total,
                  dll_sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                              for p in args.app.parent.glob('velocity_cef*.dll')},
                  app_sha256=hashlib.sha256(args.app.read_bytes()).hexdigest(),
                  fixture_sha256=hashlib.sha256(WORKLOAD).hexdigest(),
                  method='1 s samples after startup. Summed WS includes shared pages. '
                  '100% CPU = one logical core. CPU covers PIDs present in consecutive samples. '
                  'SiteCheck polls at 500 ms including idle. activate_us measures synchronous activate only. '
                  'Repeated title assignments may be coalesced by Chromium.')
    with http.server.ThreadingHTTPServer(('127.0.0.1', 0), Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        try:
            for n in (1, 8, 16, 32, 24):
                row = dict(tabs=n, phase='startup', checkpoints={}, samples=[])
                result['runs'].append(row)
                with tempfile.TemporaryDirectory(prefix='mayer-diag-') as folder:
                    run(args.app.resolve(), Path(folder), n, f'http://127.0.0.1:{server.server_port}', row)
            result['checks'] = {
                'shell_balanced': all(r['shell_balanced'] for r in result['runs']),
                'process_samples_complete': all(
                    x['missed'] == x['unknown_type'] == 0 for x in row['samples']),
            }
            result['complete'] = True
        except Exception as exc:
            result['failure'] = type(exc).__name__
            raise
        finally:
            server.shutdown()
            with args.output.open('x', encoding='utf-8') as out:
                json.dump(result, out, indent=2)


if __name__ == '__main__':
    main()
