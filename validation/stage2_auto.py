import time
import psutil
from stage2_common import diff, result, snapshot, StateUnavailable


def assess(row):
    d=row['delta']
    ticks={}
    for sample in row['samples']:
        g=sample['governor']
        if not g['partial']:
            ticks[g['timestamp_ms']]=(g['pressure'],sample['accepted'])
    high=[t for t,(p,_) in ticks.items() if p=='High']
    row['valid_pressure_ticks']=len(high)
    last=row['before']['diagnostics']['auto_discard_completed_count']
    periods=[]
    current=None
    valid=True
    for t,(pressure,n) in sorted(ticks.items()):
        if pressure not in ('High','Critical'):
            current=None
            if n!=last:
                valid=False
        else:
            if current is None:
                current=[]
                periods.append(current)
            if n<last or n-last>1:
                valid=False
            if n>last:
                current.append(t)
        last=n
    intervals=[[b-a for a,b in zip(group,group[1:])] for group in periods]
    row['spacing_intervals_ms']=intervals
    spacing=(valid and sum(map(len,periods))>=2
             and all(ms>=14900 for group in intervals for ms in group))
    if not high:
        row['reason']='No complete High tick'
    return result(row,duration=row["observed_seconds"]>=60,high_only=bool(high) and not d['auto_discard_ticks_at_critical_count']
                  and all(p!='Critical' for p,_ in ticks.values()),
                  attempted=d['auto_discard_attempted_count']>0,
                  accepted=d['auto_discard_completed_count']>=2,
                  completed=d['discard_completed_count']>=2,
                  discarded=d['tab_lifecycle_discarded_count']>=2,
                  spacing=spacing,
                  rate_limit= d['auto_discard_skipped_rate_limit_count']>0,
                  clean=all(d['auto_discard_'+k+'_count']==0 for k in
                            ('blocked','stale','needs_confirm','other_errors')))


def run(env,row):
    b=env.b
    row['extra_mib_per_tab']=env.args.extra_mib_per_tab
    a=row['before']=snapshot(b)
    if a['resident']!=32 or a['diagnostics']['auto_discard_attempted_count']:
        row['reason']='Incomplete warmup or early discard'
        return 'FAIL'
    samples=row['samples']=[]
    start=time.monotonic()
    previous=a['governor']['timestamp_ms']
    allocated=env.args.extra_mib_per_tab
    high_start=None
    row["observed_seconds"]=0
    while time.monotonic()-start < 95:
        time.sleep(1)
        try:
            s=b.state()
        except StateUnavailable:
            continue
        d=s['diagnostics']
        g=s['governor_report']
        now=time.monotonic()
        samples.append(dict(seconds=round(now-start,3),governor=g,
                            report=s['auto_discard_report'],discarded=d['tab_lifecycle_discarded_count'],
                            accepted=d['auto_discard_completed_count']))
        if g['pressure']=='Critical':
            row['reason']='Critical is a separate batch test'
            break
        if not g['partial'] and g['pressure']=='High' and high_start is None:
            high_start=now
        if high_start is not None:
            row['observed_seconds']=now-high_start
        if row['observed_seconds']>=60:
            break
        if high_start is None and now-start>=30:
            break
        if g['partial'] or previous==g['timestamp_ms']:
            continue
        previous=g['timestamp_ms']
        # One bounded increment per new Governor measurement. Leave room for drift.
        gap=1_840_000_000-g['total_private_bytes']
        step=min(10,80-allocated,max(0,gap//(32*1048576)))
        if step and g['pressure']!='High' and psutil.virtual_memory().available>(1024+32*step)*1048576:
            live={t['url'] for t in b.targets()}
            for url,page in env.pages.items():
                if url in live:
                    try:
                        page.js(f'window.grow({step})')
                    except Exception:
                        if url in {t['url'] for t in b.targets()}:
                            raise
            allocated+=step
            print('B ramp MiB/tab:',allocated,flush=True)
    z=row['after']=snapshot(b)
    row['delta']=diff(a,z)
    if row['state_read_errors'] and row['observed_seconds']<60 and not row.get('reason'):
        row['reason']='Insufficient observations after state.json gaps'
        return 'INCONCLUSIVE'
    return assess(row)
