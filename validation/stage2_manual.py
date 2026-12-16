import time
from stage2_common import diff, result, snapshot, discard


def run(env,row):
    from site_check import wait
    b=env.b
    time.sleep(30)
    a=row['before']=snapshot(b)
    if a['resident']!=24 or a['diagnostics']['auto_discard_attempted_count']:
        row['reason']='Auto discard during warmup or missing resident views'
        return 'FAIL'
    state=b.state()
    ids=[t['id'] for t in state['ui']['tabs'] if t['id']!=state['active']][:18]
    if len(set(ids))!=18:
        raise RuntimeError('Need 18 unique background tabs')
    row.update(ok_count=0,error_count=0)
    for ident in ids:
        reply=discard(b,row,ident,True,True)
        if not reply['ok']:
            row['error_count']+=1
            continue
        row['ok_count']+=1
        wait(lambda:b.state()['diagnostics']['discard_completed_count'] >=
             a['diagnostics']['discard_completed_count']+row['ok_count'])
    time.sleep(5)
    z=row['after']=snapshot(b)
    delta=row['delta']=diff(a,z)
    d=z['diagnostics']
    if delta['auto_discard_attempted_count'] or any(
            x['memory']['missed'] or x['memory']['unknown_type'] for x in (a,z)):
        row['reason']='Concurrent auto discard or incomplete process sample'
        return 'FAIL'
    row['private_bytes_saved']=a['memory']['private_bytes']-z['memory']['private_bytes']
    return result(row, accepted=row['ok_count']==18, private_fell=row['private_bytes_saved']>=100_000_000,
                  completed=delta['discard_completed_count']==18,
                  discarded=d['tab_lifecycle_discarded_count']==18,
                  background=d['tab_lifecycle_background_count']==5,
                  active=d['tab_lifecycle_active_count']==1, resident=z['resident']==6)
