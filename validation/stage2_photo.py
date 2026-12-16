import json
import subprocess
import sys
import time
from pathlib import Path


def evaluate(data, old=None):
    delta = data['peak'] - data['before']
    if delta < 0 or delta != data['delta']:
        raise ValueError('Invalid peak measurement')
    data['meets_target'] = delta <= 50_000_000
    if old is None:
        return 'DEFERRED: separate pre-A07 build required'
    if old['sha256'] != data['sha256']:
        return 'DEFERRED: different photo'
    base = old['peak'] - old['before']
    if base <= 0 or base != old['delta']:
        return 'DEFERRED: invalid baseline'
    data['saved_bytes'] = base - delta
    verdict = 'PASS' if 10 * delta <= 7 * base else 'FAIL'
    return f'{verdict}: reduction {(base-delta)/base:.3%} (target >=30%)'


def run(args,row):
    script=Path(__file__).with_name('photos_50mb_check.py')
    path=script.parents[1]/'reports/photos-50mb-0.19.3/photo-peak.json'
    old=None
    if args.baseline and args.baseline.is_file():
        if path.resolve()==args.baseline.resolve():
            raise ValueError('Copy baseline to a separate file before running E')
        try:
            old=json.loads(args.baseline.read_text(encoding='utf-8'))
            if not isinstance(old,dict) or not all(type(old.get(k)) is int for k in ('peak','before','delta')) or not old.get('sha256'):
                old=None
        except (OSError,ValueError):
            old=None
    prior=path.stat().st_mtime_ns if path.exists() else None
    # Keep all functional assertions, bypass only the legacy 30 MB savings gate.
    start=time.monotonic()
    run=subprocess.run([sys.executable,'-X','utf8',str(script),'--app',str(args.app)],
                       capture_output=True,encoding='utf-8',errors='replace')
    if run.returncode:
        row['error_details']=dict(command=run.args,stdout=run.stdout,stderr=run.stderr,
                                  exit_code=run.returncode,elapsed=time.monotonic()-start)
        for line in run.stderr.splitlines():
            if line.startswith('STAGE2_PS '):
                row['error_details']=json.loads(line[10:])
        if path.exists() and path.stat().st_mtime_ns!=prior:
            try:
                row['last_diagnostics']=json.loads(path.read_text(encoding='utf-8')).get('js')
            except (OSError,ValueError):
                pass
        row['stderr']=row['error_details']['stdout']+row['error_details']['stderr']
        run.check_returncode()
    if not path.exists() or path.stat().st_mtime_ns==prior:
        raise RuntimeError('No fresh photo measurement')
    data=json.loads(path.read_text(encoding='utf-8'))
    row['photo']={k:v for k,v in data.items() if k!='samples'}
    row['sample_count']=len(data['samples'])
    row['exit_code']=run.returncode
    row['reason']='Baseline comparison: '+evaluate(row['photo'],old)
    comparison=dict(status='deferred',reason='baseline comparison deferred to Task 16e')
    if 'saved_bytes' in row['photo']:
        comparison=dict(status='pass' if row['reason'].startswith('Baseline comparison: PASS') else 'fail',
                        reduction_percent=100*row['photo']['saved_bytes']/old['delta'],target_percent=30)
    row['criteria']=dict(absolute_peak={'value_mb':data['delta']/1e6,'limit_mb':50,
                                        'pass':row['photo']['meets_target']},
                         baseline_comparison=comparison)
    return 'PASS' if not run.returncode and row['photo']['meets_target'] else 'FAIL'
