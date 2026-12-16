"""Run Windows checks or combine saved results without starting a browser."""
import argparse
import hashlib
from datetime import datetime, timezone
import importlib
import json
import platform
import sys
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MODULES = dict(F='library', E='photo', D='scroll', C='protection', A='manual', B='auto')


def write(path, data):
    tmp = path.with_suffix('.tmp')
    tmp.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding='utf-8')
    tmp.replace(path)


def combine(folder):
    rows = {}
    for key in MODULES:
        path = folder / (key+'.json')
        if path.exists():
            row = json.loads(path.read_text(encoding='utf-8'))
            if row['scenario'] != key:
                raise ValueError('Scenario mismatch in '+str(path))
            rows[key] = row
    hashes = {r['build'] for r in rows.values()}
    data = dict(schema=1, scenarios=rows, missing=sorted(set(MODULES)-set(rows)),
                mixed_builds=len(hashes)>1, complete=len(rows)==6 and len(hashes)==1,
                passed=len(rows)==6 and len(hashes)==1 and all(r['status']=='PASS' for r in rows.values()))
    recorded=[r for r in rows.values() if 'runtime' in r]
    if recorded:
        latest=max(recorded,key=lambda r:r['started'])
        same=[r for r in recorded if r['build']==latest['build']
              and r['runtime']['exe_path']==latest['runtime']['exe_path']
              and r['scenario'] in 'ACD']
        checked=max(same,key=lambda r:r['started'],default=latest)
        data['runtime_compat']=checked['runtime_compat']
        data['runtime']=dict(latest['runtime'],native_action_84=checked['runtime_compat']['native_action_84'])
    write(folder/'combined.json', data)
    print(folder/'combined.json', {k:r['status'] for k,r in rows.items()}, 'missing', data['missing'])
    return data


def build_id(app):
    h = hashlib.sha256()
    for path in (app, app.with_suffix('.dll'), app.parent/'assets/dashboard.js', app.parent/'libcef.dll'):
        with path.open('rb') as f:
            for chunk in iter(lambda:f.read(1048576), b''):
                h.update(chunk)
    return h.hexdigest()


INCOMPATIBLE = ('Runtime несовместим. Отсутствует native_action 84. '
                'Пересоберите velocity_cef.dll из mayersttly-task16c.zip '
                'и скопируйте в runtime-каталог перед повторным запуском.')


def runtime_info(app):
    info={}
    for kind,path in [('exe',app),('dll',app.with_suffix('.dll'))]:
        content=path.read_bytes()
        info[kind+'_path']=str(path)
        info[kind+'_sha256']=hashlib.sha256(content).hexdigest()
        info[kind+'_size']=len(content)
        info[kind+'_mtime']=datetime.fromtimestamp(path.stat().st_mtime,timezone.utc).isoformat()
        if kind=='dll':
            info['discard_result_in_dll']=b'discard_result' in content
    return info


def wait_ready(b,diag):
    deadline=time.monotonic()+30
    while time.monotonic()<deadline:
        code=b.process.poll()
        if code is not None:
            raise RuntimeError(f'Browser exited before readiness (exit_code={code})')
        try:
            trace=(b.directory/'startup.jsonl').read_text(encoding='utf-8')
            stages=[json.loads(line)['stage'] for line in trace.splitlines() if line.strip()]
            diag['stages']=stages
            if 'window_ready' in stages:
                state=b.state()
                diag['last_command']=state.get('last_command')
                if state.get('native') and 'diagnostics' in state and 'last_command' in state:
                    return
        except (OSError,ValueError,KeyError) as exc:
            diag['last_read_error']=str(exc)
        time.sleep(.5)
    raise TimeoutError('window_ready or SiteCheck diagnostics unavailable after 30 s')


def probe_84(b,diag):
    for attempt in range(1,4):
        start=time.monotonic()
        entry=dict(attempt=attempt)
        diag['attempts'].append(entry)
        try:
            reply=b.command('native_action',command=84,tab_id=999999999,
                            force=False,confirmed=False,reply_seconds=5)
        except AssertionError as exc:
            entry['outcome']=str(exc)
            try:
                entry['last_command']=b.state().get('last_command')
                entry['command_pending']=(b.control/'command.json').exists()
            except (OSError,ValueError) as read_error:
                entry['state_error']=str(read_error)
            if str(exc)!='Condition timed out' or attempt==3:
                raise
            continue
        finally:
            entry['seq']=getattr(b,'sequence',None)
            entry['seconds']=round(time.monotonic()-start,3)
        result=reply.get('discard_result')
        if result=={'ok':False,'error':'Missing'}:
            entry['outcome']='Missing'
            return True,'Compatible'
        entry['outcome']=f'Unexpected preflight reply: {result!r}'
        return False,INCOMPATIBLE.rstrip('.')
    raise AssertionError('No attempt')


def preflight(args,keys):
    if not set(keys).intersection('ACD'):
        return dict(native_action_84=None,reason='Not required for B/E/F')
    from stage2_common import session
    start=time.monotonic()
    diag=dict(attempts=[],phase='launch')
    try:
        with session(args,'probe',{}) as env:
            b=env.b
            diag.update(phase='readiness',state_path=str(b.control/'state.json'),
                        startup_path=str(b.directory/'startup.jsonl'))
            try:
                wait_ready(b,diag)
                diag['phase']='command 84'
                compatible,message=probe_84(b,diag)
                diag['phase']='shutdown'
            except Exception:
                for name,path in [('process.log',b.directory/'process.log'),
                                  ('startup.jsonl',b.directory/'startup.jsonl')]:
                    try:
                        dest=args.out/('preflight-'+name)
                        dest.write_bytes(path.read_bytes())
                        diag[name]=str(dest)
                    except OSError:
                        pass
                raise
        diag['phase']='complete'
    except Exception as exc:
        compatible=None
        message=f"Preflight error ({diag['phase']}): {exc}"
    diag['elapsed']=round(time.monotonic()-start,3)
    attempts=', '.join(f"#{a['attempt']} {a.get('outcome','error')} ({a['seconds']}s)"
                       for a in diag['attempts'])
    reason=(f"{message}. Attempts={len(diag['attempts'])} [{attempts}]. "
            f"Total={diag['elapsed']}s. State={diag.get('state_path')}. "
            f"Log={diag.get('startup.jsonl',diag.get('startup_path'))}")
    return dict(native_action_84=compatible,reason=reason,**diag)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--app', type=Path, default=ROOT/'runtime-0.19.3/velocity_cef.exe')
    parser.add_argument('--out', type=Path, default=ROOT/'reports/stage2')
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--scenario', choices=[*MODULES,'all'])
    group.add_argument('--all',dest='scenario',action='store_const',const='all')
    group.add_argument('--report', choices=['combined'])
    parser.add_argument('--baseline', type=Path, help='Optional pre-A07 photo-peak.json for E (30%% comparison)')
    parser.add_argument('--extra-mib-per-tab', type=int, default=0, help='B only, extra initial MiB 0..32; default 0 for High ramp')

    args = parser.parse_args()
    args.out = args.out.resolve()
    args.out.mkdir(exist_ok=True, parents=True)
    if args.report:
        return 0 if combine(args.out)['passed'] else 2
    if not 0 <= args.extra_mib_per_tab <= 32:
        parser.error('Expected 0..32 MiB')
    if platform.system()!='Windows' or not sys.maxsize>2**32:
        parser.error('Windows x64 and a packaged MSVC build are required')
    args.app = args.app.resolve()
    build = build_id(args.app)
    keys = [args.scenario] if args.scenario in MODULES else list(MODULES)
    runtime=runtime_info(args.app)
    compat=preflight(args,keys)
    runtime['native_action_84']=compat['native_action_84']
    print('Runtime',args.app,compat,flush=True)
    ok = True
    for key in keys:
        row = dict(scenario=key, build=build, os=platform.platform(), started=time.time(), status='ERROR')
        row.update(runtime=runtime,runtime_compat=compat)
        if key in 'ACD' and compat['native_action_84'] is not True:
            row.update(status='SKIPPED',reason=compat['reason'],seconds=0)
            write(args.out/(key+'.json'),row)
            print(key,'SKIPPED',flush=True)
            ok=False
            continue
        row['error_details']=dict(stdout='',stderr='',exit_code=None)
        print('Stage 2',key,MODULES[key],flush=True)
        try:
            mod = importlib.import_module('stage2_'+MODULES[key])
            if key=='E':
                status = mod.run(args,row)
            else:
                from stage2_common import session
                with session(args,key,row) as env:
                    status = mod.run(env,row)
            row['status'] = status
        except Exception as exc:
            from stage2_common import StateUnavailable
            if key=='B' and isinstance(exc,StateUnavailable):
                row.update(status='INCONCLUSIVE',reason=str(exc))
            else:
                row['error']=type(exc).__name__+': '+str(exc)
                details=row['error_details']
                if isinstance(exc,subprocess.CalledProcessError) and not details.get('command'):
                    def decode(x):
                        return x.decode('utf-8','replace') if isinstance(x,bytes) else x or ''
                    details.update(command=exc.cmd,exit_code=exc.returncode,
                                   stdout=decode(exc.stdout),stderr=decode(exc.stderr))
                details.setdefault('elapsed',time.time()-row['started'])
                row['stderr']=details['stdout']+details['stderr']
        finally:
            row['seconds'] = round(time.time()-row['started'],2)
            write(args.out/(key+'.json'),row)
        print(key,row['status'],row.get('error',''),flush=True)
        ok &= row['status']=='PASS'
    combine(args.out)
    return 0 if ok else 2


if __name__=='__main__':
    sys.exit(main())
