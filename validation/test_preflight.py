import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch, MagicMock
import verify_stage2 as runner
import stage2_auto


class PreflightTests(unittest.TestCase):
    def exercise(self, key, reply, expected):
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder)
            app=root/'custom.exe'
            app.write_bytes(b'fake')
            app.with_suffix('.dll').write_bytes(b'discard_result')
            (root/'libcef.dll').write_bytes(b'cef')
            (root/'assets').mkdir()
            (root/'assets/dashboard.js').write_bytes(b'js')
            cli=['verify','--app',str(app),'--out',folder,'--scenario',key]
            module=MagicMock()
            module.run.return_value='PASS'
            with patch.object(runner,'wait_ready'), patch('sys.argv',cli), patch('stage2_common.session') as session, patch.object(runner.importlib,'import_module',return_value=module):
                session.return_value.__enter__.return_value.b.sequence=1
                command=session.return_value.__enter__.return_value.b.command
                command.return_value=reply
                runner.main()
                if key in 'ACD':
                    command.assert_called_once_with('native_action',command=84,tab_id=999999999,force=False,confirmed=False,reply_seconds=5)
                else:
                    command.assert_not_called()
                self.assertEqual(module.run.call_count,int(expected=='PASS'))
            data=json.loads((root/'combined.json').read_text(encoding='utf-8'))
            self.assertEqual(data['scenarios'][key]['status'],expected)
            self.assertTrue(data['runtime']['discard_result_in_dll'])
            self.assertEqual(data['runtime']['dll_size'],14)
            return data['runtime_compat']['native_action_84']

    def test_old(self):
        for key in 'ACD':
            self.assertIs(self.exercise(key,{},'SKIPPED'),False)

    def test_new(self):
        for key in 'ACD':
            self.assertIs(self.exercise(key,dict(discard_result=dict(ok=False,error='Missing')),'PASS'),True)

    def test_independent(self):
        for key in 'BEF':
            self.assertIsNone(self.exercise(key,{},'PASS'))

    def test_spacing(self):
        for duration,level,expected in [(14900,'High',True),(14899,'High',False),
                                        (10006,'Elevated',True),(10006,'Normal',True),
                                        (10006,'Critical',False)]:
            samples=[dict(governor=dict(timestamp_ms=t,pressure=p,partial=False),accepted=n)
                     for t,p,n in [(0,'High',1),(5000,level,1),(duration,'High',2)]]
            d=dict(auto_discard_ticks_at_critical_count=0,auto_discard_attempted_count=2,
                   auto_discard_completed_count=2,discard_completed_count=2,
                   tab_lifecycle_discarded_count=2,auto_discard_skipped_rate_limit_count=1)
            for k in ('blocked','stale','needs_confirm','other_errors'):
                d['auto_discard_'+k+'_count']=0
            row=dict(samples=samples,delta=d,observed_seconds=60,
                     before=dict(diagnostics=dict(auto_discard_completed_count=0)))
            stage2_auto.assess(row)
            self.assertEqual(row['checks']['spacing'],expected)

    def test_slow_start(self):
        with tempfile.TemporaryDirectory() as folder:
            b=MagicMock()
            b.directory=Path(folder)
            b.process.poll.return_value=None
            b.state.side_effect=[PermissionError(),dict(native={'active':True},diagnostics={},last_command=0)]
            def ready(seconds):
                self.assertEqual(seconds,.5)
                (b.directory/'startup.jsonl').write_text('{"stage":"window_ready"}')
            with patch.object(runner.time,'sleep',side_effect=ready) as delay:
                runner.wait_ready(b,{})
            self.assertEqual(delay.call_count,2)

    def test_start_timeout(self):
        b=MagicMock()
        b.process.poll.return_value=None
        with patch.object(runner.time,'monotonic',side_effect=[0,31]):
            with self.assertRaises(TimeoutError):
                runner.wait_ready(b,{})
        b.command.assert_not_called()

    def test_retry(self):
        b=MagicMock()
        b.command.side_effect=[AssertionError('Condition timed out')]*2+[dict(discard_result=dict(ok=False,error='Missing'))]
        diag={'attempts':[]}
        self.assertTrue(runner.probe_84(b,diag)[0])
        self.assertEqual(len(diag['attempts']),3)

    def test_no_reply(self):
        with tempfile.TemporaryDirectory() as folder, patch('stage2_common.session') as session, patch.object(runner,'wait_ready'):
            b=session.return_value.__enter__.return_value.b
            b.directory=b.control=Path(folder)
            (b.directory/'startup.jsonl').write_text('trace')
            b.command.side_effect=AssertionError('Condition timed out')
            args=MagicMock(out=b.directory)
            result=runner.preflight(args,['D'])
            self.assertIsNone(result['native_action_84'])
            self.assertEqual(b.command.call_count,3)
            self.assertIn('Attempts=3',result['reason'])
            self.assertEqual(Path(result['startup.jsonl']).read_text(),'trace')
