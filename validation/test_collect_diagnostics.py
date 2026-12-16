"""Offline checks of the collector. No browser or Windows runtime required."""
from contextlib import nullcontext
from types import SimpleNamespace as NS
import unittest
from unittest.mock import patch

import collect_diagnostics as diag


class Process:
    def __init__(self, pid, children=()):
        self.pid, self.tree = pid, children
        self.seconds = self.created = 1

    def children(self, recursive):
        assert recursive
        return self.tree

    def oneshot(self):
        return nullcontext()

    def memory_info(self):
        return NS(private=100, rss=250)

    def cmdline(self):
        return ['--type=renderer'] if self.pid == 2 else []

    def create_time(self):
        return self.created

    def cpu_times(self):
        return NS(user=self.seconds, system=0)


class FixtureBrowser:
    def __init__(self):
        self.tabs = [dict(title='') for _ in range(24)]
        self.connections = {}
        self.process = NS(poll=lambda: None)
        self.count = self.changes = self.active = 0

    def state(self):
        return dict(tabs=self.tabs, resident_views=len(self.tabs), diagnostics=dict(
            activation_count=self.count, activation_last_us=10,
            title_event_count=self.changes))

    def command(self, action, **kw):
        if action == 'select':
            self.active = kw['index']
            self.count += 1
        elif action == 'new_tab':
            self.tabs.append({})
        elif action == 'close_tab':
            self.tabs.pop()
        else:
            raise ValueError(action)
        return self.state()

    def page(self, url):
        def js(expr):
            if expr.startswith('document.title='):
                self.tabs[self.active]['title'] = diag.json.loads(expr.split('=', 1)[1])
                self.changes += 1
            return True
        return NS(js=js, ws=NS(close=lambda: None))


class CollectorTest(unittest.TestCase):
    def test_tree_and_pid_reuse(self):
        child = Process(2)
        root = Process(1, [child])
        first, state = diag.measure(root, None, 1)
        self.assertIsNone(first['cpu_one_core_percent'])
        self.assertEqual(first['private_bytes'], 200)
        self.assertEqual(first['working_set_bytes'], 500)
        self.assertEqual(first['renderers'], 1)
        child.created, child.seconds = 2, 10
        root.seconds += .5
        second, _ = diag.measure(root, state, 2)
        self.assertEqual(second['cpu_one_core_percent'], 50)

    def test_percentiles(self):
        self.assertEqual(diag.summary(list(range(100, 0, -1)))['p95'], 95)
        self.assertEqual(diag.summary([7])['p99'], 7)

    @patch.object(diag.time, 'sleep')
    def test_protocol(self, sleep):
        b = FixtureBrowser()
        row = dict(checkpoints={})
        def wait(fn):
            value = fn()
            self.assertTrue(value)
            return value
        diag.exercise(b, row, [str(i) for i in range(24)], wait)
        self.assertEqual(row['deltas']['switch']['activation_count'], 100)
        self.assertEqual(row['cycles_completed'], 200)
        self.assertEqual(b.changes, 200)
        self.assertEqual(len(b.tabs), 24)
        self.assertEqual(sum(args[0][0] == 10 for args in sleep.call_args_list), 60)


if __name__ == '__main__':
    unittest.main()
