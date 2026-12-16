"""Measure renderer Private Bytes during the existing Windows photo UI check."""
import hashlib
import json
import subprocess
import threading
import time

import psutil


def fixture(path):
    # System.Drawing runs in a separate process before the measurement.
    script = r"""
Add-Type -AssemblyName System.Drawing
$b = New-Object System.Drawing.Bitmap 6000,4000
$g = [Drawing.Graphics]::FromImage($b)
try {
  $g.Clear([Drawing.Color]::DarkBlue)
  for ($i=0; $i -lt 6000; $i+=100) {
    $g.FillEllipse([Drawing.Brushes]::Orange,$i,($i % 3900),75,75)
  }
  $b.Save($env:PHOTO_FIXTURE,[Drawing.Imaging.ImageFormat]::Jpeg)
} finally { $g.Dispose(); $b.Dispose() }
"""
    import os
    subprocess.run(['powershell.exe', '-NoProfile', '-Command', "$ErrorActionPreference='Stop';"+script],
                   env={**os.environ, 'PHOTO_FIXTURE': str(path.resolve())}, check=True,
                   creationflags=subprocess.CREATE_NO_WINDOW)


def renderer_set(parent):
    return {p.pid: p for p in parent.children(recursive=True) if '--type=renderer' in p.cmdline()}


def measure(browser, editor, upload, work, out, baseline):
    path = work / '24mp.jpg'
    fixture(path)
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    parent = psutil.Process(browser.process.pid)
    time.sleep(.5)
    processes = renderer_set(parent)
    if not processes:
        raise RuntimeError('No renderer processes')
    rows, errors = [], []
    stop = threading.Event()
    start = time.perf_counter()

    def sample():
        usage = {pid: p.memory_info().private for pid, p in processes.items()}
        rows.append(dict(ms=round(1000*(time.perf_counter()-start), 2),
                         private_bytes=sum(usage.values()), by_pid=usage))

    def monitor():
        try:
            while not stop.wait(.005):
                sample()
        except Exception as exc:
            errors.append(str(exc))

    sample()
    worker = threading.Thread(target=monitor)
    worker.start()
    try:
        upload(path)
        finished_ms = 1000*(time.perf_counter()-start)
    finally:
        stop.set()
        worker.join()
    sample()
    if errors or len(rows)<3 or processes.keys()!=renderer_set(parent).keys():
        raise RuntimeError(f'Unstable renderer sample: {errors}')
    stats = editor.js('window.photoImportDiagnostics || null')
    # Wait for the displayed thumbnail independently of the importer.
    value = editor.call('Runtime.evaluate', expression="""(async()=>{
      const img=document.querySelector('#widget-photo');await img.decode();
      return [img.naturalWidth,img.naturalHeight,document.querySelectorAll('.photo-item').length]
    })()""", returnByValue=True, awaitPromise=True)['result']['value']
    if value != [512,341,1]:
        raise RuntimeError(f'Unexpected 24MP import: {value}')
    time.sleep(.5)
    sample()
    peak = max(rows[:-1], key=lambda r:r['private_bytes'])
    before = rows[0]['private_bytes']
    report = dict(phase='import 24MP photo', sha256=digest, before=before,
                  peak=peak['private_bytes'], peak_ms=peak['ms'], finished_ms=finished_ms,
                  after=rows[-1]['private_bytes'], delta=peak['private_bytes']-before,
                  js=stats, samples=rows)
    if baseline:
        old=json.loads(baseline.read_text(encoding='utf-8'))
        if old['sha256']!=digest:
            raise RuntimeError('Different baseline photo')
        report['saved_bytes']=old['delta']-report['delta']
        report['meets_target']=report['saved_bytes']>=30_000_000
    dest=out/'photo-peak.json'
    if baseline and dest.resolve()==baseline.resolve():
        dest=out/'photo-peak-current.json'
    dest.write_text(json.dumps(report,indent=2),encoding='utf-8')
    editor.js("document.querySelector('#reset-photos').click();true")
    return report
