import time
from stage2_common import diff, result, snapshot, discard


def run(env,row):
    from site_check import wait
    b=env.b
    b.command('select',index=0)
    page=b.page(env.urls[0])
    page.js('window.scrollTo(0,1500);true')
    time.sleep(.65)
    row['original_y']=page.js('window.scrollY')
    tab=b.state()['ui']['tabs'][0]['id']
    wait(lambda:any(i==tab and 'DeepScroll' in w for i,w in b.state()['discard_warnings']))
    b.command('select',index=1)
    a=row['before']=snapshot(b)
    if not discard(b,row,tab,True,True)['ok']:
        return result(row,accepted=False)
    wait(lambda:b.state()['diagnostics']['tab_lifecycle_discarded_count']==1)
    wait(lambda:all(t['url']!=env.urls[0] for t in b.targets()))
    b.command('select',index=0)
    wait(lambda:b.state()['active']==tab)
    restored=b.page(env.urls[0])
    wait(lambda:restored.js('window.fixtureReady===true'))
    time.sleep(2)
    row['restored_y']=restored.js('window.scrollY')
    z=row['after']=snapshot(b)
    delta=row['delta']=diff(a,z)
    return result(row,original=row['original_y']==1500,position=abs(row['restored_y']-row['original_y'])<=50,
                  confirmed=delta['discard_confirmed_manual_count']==1,
                  restored=delta['scroll_restored_count']>=1)
