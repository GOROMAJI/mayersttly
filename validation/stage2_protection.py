import time
from stage2_common import diff, result, snapshot, discard, tab_id


def run(env,row):
    from site_check import wait
    b=env.b
    a=row['before']=snapshot(b)
    audio=tab_id(b,1)
    form=tab_id(b,0)

    def background():
        # Move the target outside the three most recently activated tabs.
        for index in (2,3,4):
            b.command('select',index=index)
        time.sleep(1)

    b.command('select',index=1)
    mic=b.page(env.urls[1])
    mic.js("""window.captureState='waiting';
        navigator.mediaDevices.getUserMedia({audio:true}).then(s=>{
          window.mockStream=s;window.captureState=s.getAudioTracks()[0].readyState
        }).catch(e=>window.captureState=e.name);true""",True)
    prompts=wait(lambda:b.state()['prompts'])
    if len(prompts)!=1 or prompts[0]['origin'].rstrip('/')!=env.urls[1].split('/workload')[0]:
        raise RuntimeError('Unexpected permission prompt')
    b.command('allow')
    wait(lambda:mic.js("window.captureState==='live'"))
    try:
        background()
        for force in (False,True):
            reply=discard(b,row,audio,force,force)
            if reply!={'ok':False,'error':'Blocked','reason':'WebRtcAudio'}:
                return result(row,blocking=False)
        row['capture_live']=mic.js("mockStream.getAudioTracks()[0].readyState==='live'")
        mid=row['blocking']=snapshot(b)
    finally:
        if all(t['url']!=env.urls[1] for t in b.targets()):
            row['capture_live']=False
        else:
            mic.js("mockStream.getTracks().forEach(t=>t.stop());true")
    checks=diff(a,mid)
    if (checks['discard_blocked_webrtc_audio_count']!=2 or checks['discard_requested_count']
            or checks['tab_lifecycle_discarded_count'] or not row['capture_live']):
        return result(row,blocking=False)
    b.command('select',index=0)
    page=b.page(env.urls[0])
    page.js("let field=document.getElementById('input');field.value='fixture';field.dispatchEvent(new Event('input',{bubbles:true}));true")
    time.sleep(1.3)
    background()
    if discard(b,row,form,False)!={'ok':False,'error':'Blocked','reason':'UnsavedForms'}:
        return result(row,strong_auto=False)
    prompt=discard(b,row,form,True)
    if prompt['ok'] or prompt.get('error')!='NeedsConfirmation' or 'UnsavedForms' not in prompt.get('reasons',[]):
        return result(row,strong_manual=False)
    if not discard(b,row,form,True,True)['ok']:
        return result(row,confirmed=False)
    wait(lambda:b.state()['diagnostics']['discard_completed_count']>a['diagnostics']['discard_completed_count'])
    wait(lambda:all(t['url']!=env.urls[0] for t in b.targets()))
    z=row['after']=snapshot(b)
    delta=row['delta']=diff(a,z)
    return result(row,blocking=True,strong_auto=delta['discard_blocked_strong_count']==1,
                  prompt=delta['discard_needs_confirm_forms_count']==1,
                  confirmed=delta['discard_confirmed_manual_count']==1,
                  completed=delta['discard_completed_count']==1 and delta['tab_lifecycle_discarded_count']==1,
                  target=all(t['url']!=env.urls[0] for t in b.targets()) and z['resident']==4)
