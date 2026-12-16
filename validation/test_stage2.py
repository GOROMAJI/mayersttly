"""Offline checks for Stage 2 reporting. No application is launched."""
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace
import stage2_auto
from stage2_library import seed
from verify_stage2 import combine, write, MODULES


class Stage2Tests(unittest.TestCase):
    def setUp(self):
        tmp=tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder=Path(tmp.name)

    def test_seed(self):
        seed(self.folder)
        p=self.folder/'library.json'
        self.assertLess(p.stat().st_size,8*1024*1024)
        d=json.loads(p.read_text(encoding='utf-8'))
        self.assertEqual([len(d[k]) for k in ('history','bookmarks','downloads')],[2000,2000,100])

    def test_missing(self):
        self.assertEqual(len(combine(self.folder)['missing']),6)

    def test_build(self):
        for k in MODULES:
            write(self.folder/(k+'.json'),dict(scenario=k,build='a',status='PASS'))
        self.assertTrue(combine(self.folder)['passed'])
        write(self.folder/'A.json',dict(scenario='A',build='b',status='PASS'))
        self.assertTrue(combine(self.folder)['mixed_builds'])
        write(self.folder/'A.json',dict(scenario='A',build='a',status='INCONCLUSIVE'))
        self.assertFalse(combine(self.folder)['passed'])

    def auto(self,level,accepted,blocked,gaps=()):
        def counters(n,b):
            return dict(auto_discard_completed_count=n,auto_discard_blocked_count=b,
                        auto_discard_attempted_count=n,discard_completed_count=n,
                        auto_discard_stale_count=0,auto_discard_ticks_at_critical_count=0,
                        auto_discard_needs_confirm_count=0,auto_discard_other_errors_count=0,
                        auto_discard_skipped_rate_limit_count=n,tab_lifecycle_discarded_count=n)
        clock=[0]
        row={'state_read_errors':0}
        def sleep(n):
            clock[0]+=n
        def state():
            if clock[0] in gaps:
                row['state_read_errors']+=1
                raise stage2_auto.StateUnavailable()
            return dict(diagnostics=counters(min(accepted,1+(clock[0]-1)//15),blocked),
                        auto_discard_report={},governor_report=dict(timestamp_ms=clock[0]*1000,
                        pressure=level,partial=False,total_private_bytes=1_840_000_000))
        env=SimpleNamespace(args=SimpleNamespace(extra_mib_per_tab=0),b=SimpleNamespace(state=state))
        frames=[dict(diagnostics=counters(0,0),resident=32,governor=dict(timestamp_ms=0)),
                dict(diagnostics=counters(accepted,blocked))]
        with patch.object(stage2_auto,'snapshot',side_effect=frames),patch.object(stage2_auto.time,'sleep',sleep),patch.object(stage2_auto.time,'monotonic',lambda:clock[0]):
            return stage2_auto.run(env,row)

    def test_auto(self):
        self.assertEqual(self.auto('Normal',0,0),'FAIL')
        self.assertEqual(self.auto('High',0,0),'FAIL')
        self.assertEqual(self.auto('High',3,0,[45]),'PASS')
        self.assertEqual(self.auto('High',3,1),'FAIL')
        self.assertEqual(self.auto('High',3,0,range(45,100)),'INCONCLUSIVE')

    def test_reader(self):
        from stage2_common import reader,StateUnavailable
        from unittest.mock import Mock
        row={}
        read=Mock(side_effect=[PermissionError()]*3+[{'diagnostics':{'x':1}}])
        state=reader(read,row)
        with patch('stage2_common.time.sleep') as delay:
            with self.assertRaises(StateUnavailable):
                state()
            self.assertEqual(delay.call_count,2)
            self.assertEqual(read.call_count,3)
            self.assertEqual(row['state_read_errors'],1)
            self.assertEqual(state()['diagnostics'],{'x':1})

    def test_84(self):
        from stage2_common import discard
        from unittest.mock import Mock
        b=Mock()
        b.command.return_value=dict(last_command=9,discard_result={'ok':True})
        row={}
        self.assertTrue(discard(b,row,17,True,True)['ok'])
        b.command.assert_called_once_with('native_action',command=84,tab_id=17,force=True,confirmed=True)
        b.command.return_value={}
        with self.assertRaises(RuntimeError):
            discard(b,row,17,False)

    def test_photo(self):
        from stage2_photo import evaluate
        for n,expected in [(50_000_000,True),(50_000_001,False)]:
            data=dict(peak=n,before=0,delta=n)
            self.assertTrue(evaluate(data).startswith('DEFERRED'))
            self.assertEqual(data['meets_target'],expected)

    def test_manual(self):
        import stage2_manual
        from unittest.mock import Mock
        b=Mock()
        b.state.return_value=dict(active=2,ui=dict(tabs=[dict(id=i) for i in range(24)]),
                                  diagnostics=dict(discard_completed_count=18))
        b.command.return_value=dict(last_command=1,discard_result={'ok':True})
        def frame(n,saved):
            return dict(resident=24-n,memory=dict(private_bytes=300_000_000-saved,missed=0,unknown_type=0),
                        diagnostics=dict(discard_completed_count=n,auto_discard_attempted_count=0,
                                         tab_lifecycle_discarded_count=n,tab_lifecycle_active_count=1,
                                         tab_lifecycle_background_count=23-n))
        for saved,status in [(100_000_000,'PASS'),(99_999_999,'FAIL')]:
            row={}
            with patch.object(stage2_manual,'snapshot',side_effect=[frame(0,0),frame(18,saved)]),patch.object(stage2_manual.time,'sleep'):
                self.assertEqual(stage2_manual.run(SimpleNamespace(b=b),row),status)
            self.assertEqual(row['ok_count'],18)
            self.assertNotIn(2,[x['tab_id'] for x in row['requests']])

    def test_protection(self):
        import stage2_protection as mod
        from unittest.mock import Mock
        b=Mock()
        urls=['http://127.0.0.1/workload?tab='+str(i) for i in range(5)]
        b.state.return_value=dict(ui=dict(tabs=[dict(id=i) for i in range(5)]),
            prompts=[dict(origin='http://127.0.0.1')],diagnostics=dict(discard_completed_count=1))
        b.targets.return_value=[dict(url=urls[1])]
        b.page.return_value.js.return_value=True
        def frame(audio,n):
            return dict(resident=5-n,diagnostics=dict(discard_blocked_webrtc_audio_count=audio,
                discard_requested_count=n,tab_lifecycle_discarded_count=n,discard_completed_count=n,
                discard_confirmed_manual_count=n,discard_needs_confirm_forms_count=n,discard_blocked_strong_count=n))
        blocked=dict(ok=False,error='Blocked',reason='WebRtcAudio')
        for confirm,status in [(blocked,'PASS'),(dict(ok=True),'FAIL')]:
            replies=[blocked,confirm,dict(ok=False,error='Blocked',reason='UnsavedForms'),
                     dict(ok=False,error='NeedsConfirmation',reasons=['UnsavedForms']),dict(ok=True)]
            b.command.side_effect=lambda action,**kw: dict(last_command=1,discard_result=replies.pop(0)) if action=='native_action' else {}
            with patch.object(mod,'snapshot',side_effect=[frame(0,0),frame(2,0),frame(2,1)]),patch.object(mod.time,'sleep'):
                self.assertEqual(mod.run(SimpleNamespace(b=b,urls=urls),{}),status)

    def test_scroll(self):
        import stage2_scroll as mod
        from unittest.mock import Mock
        b=Mock()
        b.state.return_value=dict(active=7,ui=dict(tabs=[dict(id=7)]),discard_warnings=[[7,['DeepScroll']]],
                                  diagnostics=dict(tab_lifecycle_discarded_count=1))
        b.targets.return_value=[]
        b.command.return_value=dict(last_command=1,discard_result=dict(ok=True))
        def frame(n):
            return dict(diagnostics=dict(discard_confirmed_manual_count=n,scroll_restored_count=n))
        for y,status in [(1450,'PASS'),(1551,'FAIL')]:
            b.page.return_value.js.side_effect=[True,1500,True,y]
            with patch.object(mod,'snapshot',side_effect=[frame(0),frame(1)]),patch.object(mod.time,'sleep'):
                self.assertEqual(mod.run(SimpleNamespace(b=b,urls=['fixture']),{}),status)
