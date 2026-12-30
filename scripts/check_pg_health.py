#!/usr/bin/env python3
"""Stale outputs and failed observations cannot look like a healthy service."""
import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import pg_health as health
import check_dispatch as dispatch


class Health(unittest.TestCase):
    def fixture(self):
        now = 1800000000
        return now, {name: {'ok': True, 'value': value} for name, value in {
            'database': {'snapshot': {'daemon_at': health.instant(now), 'at': health.instant(now), 'engine': 'engine', 'settle_queue_rows': 0},
                         'inventory': {'started_at': health.instant(now), 'engine': 'engine'}, 'sessions': []},
            'board': {'rows': 1},
            'services': {'wfsim-factoryd.service': {'ActiveState': 'active'},
                         'wfsim-task-archive.timer': {'ActiveState': 'active'},
                         'wfsim-task-archive.service': {'ExecMainStatus': '0'}},
            'resources': {'disk_free_bytes': 20 * 1024**3}}.items()}

    def test_active_services_do_not_hide_stale_outputs_or_lock_failure(self):
        now, probes = self.fixture()
        self.assertEqual(health.assess(probes, now=now)['status'], 'healthy')
        probes['database']['value']['publication_wait'] = {'available_at': health.instant(now - 86400)}
        db = probes['database']['value']
        db['inventory']['started_at'] = health.instant(now - 14400)
        db['sessions'] = [{'state': 'idle in transaction', 'transaction_seconds': 400, 'idle_seconds': 400}, {'blockers': [123]}]
        report = health.assess(probes, now=now)
        self.assertEqual(set(report['alerts']), {'board_publication_wait', 'inventory_stale', 'idle_transaction', 'database_lock_wait'})
        self.assertEqual(report['event'], 'incident')
        repeated = health.assess(probes, report, now + 60)
        self.assertEqual(repeated['incident_id'], report['incident_id'])
        self.assertEqual(repeated['event'], 'sample')
        recovered = health.assess(self.fixture()[1], repeated, now + 60)
        self.assertEqual(recovered['event'], 'recovered')
        self.assertEqual(recovered['incident_id'], report['incident_id'])

    def test_public_board_reads_the_selected_revision(self):
        head = {'weapon': 'weapon', 'ruler': 'ruler', 'revision': 'a' * 64, 'rows': 0}
        keys = {k: head[k] for k in ('weapon', 'ruler', 'revision')}
        catalog = {'ok': True, 'partitions': [head]}
        page = {'ok': True, **keys, 'count': 0, 'rows': []}
        with patch.object(health, 'board_json', side_effect=[catalog, page]) as fetch:
            self.assertEqual(health.public_board(), head)
            self.assertEqual(fetch.call_args.args, ('', keys))
        for broken in ({'revision': 'other'}, {'rows': [1]}, {'ok': False}):
            with patch.object(health, 'board_json', side_effect=[catalog, {**page, **broken}]):
                with self.assertRaisesRegex(RuntimeError, 'board_page_mismatch'):
                    health.public_board()

    def test_daemon_liveness_and_snapshot_freshness_are_independent(self):
        now, probes = self.fixture()
        snapshot = probes['database']['value']['snapshot']
        snapshot['at'] = health.instant(now - 601)
        self.assertEqual(health.assess(probes, now=now)['alerts'], ['snapshot_stale'])
        snapshot['at'] = health.instant(now)
        snapshot['daemon_at'] = health.instant(0)
        snapshot['daemon_commit'] = ''
        self.assertEqual(health.assess(probes, now=now)['alerts'], ['daemon_stale'])
        snapshot['at'] = ''
        self.assertEqual(health.assess(probes, now=now)['alerts'], ['daemon_stale', 'snapshot_stale'])
        probes['database']['value']['snapshot'] = None
        self.assertEqual(health.assess(probes, now=now)['alerts'],
                         ['daemon_stale', 'inventory_engine_mismatch', 'snapshot_stale'])

    def test_long_capture_with_recent_activity_is_not_an_idle_stall(self):
        now, probes = self.fixture()
        probes['database']['value']['sessions'] = [{'state': 'idle in transaction', 'transaction_seconds': 1800, 'idle_seconds': 2}]
        self.assertNotIn('idle_transaction', health.assess(probes, now=now)['alerts'])

    def test_unknown_observation_is_failure_and_capture_age_wins(self):
        now, probes = self.fixture()
        for name in probes:
            bad = copy.deepcopy(probes); bad[name] = {'ok': False, 'error': 'timeout'}
            self.assertIn('probe_failed:' + name, health.assess(bad, now=now)['alerts'])
        probes['database']['value']['inventory'].update(at=health.instant(now), started_at=health.instant(now - 14400), engine='old')
        self.assertIn('inventory_stale', health.assess(probes, now=now)['alerts'])
        self.assertIn('inventory_engine_mismatch', health.assess(probes, now=now)['alerts'])

    def test_settlement_backlog_recovery_and_bounded_history(self):
        now, probes = self.fixture()
        probes['database']['value']['snapshot']['settle_queue_rows'] = 3
        first = health.assess(probes, now=now)
        self.assertNotIn('settlement_backlog', first['alerts'])
        later = health.assess(probes, first, now + 601)
        self.assertIn('settlement_backlog', later['alerts'])
        probes['database']['value']['snapshot']['settle_queue_rows'] = 0
        self.assertIsNone(health.assess(probes, later, now + 602)['settlement_backlog_since'])
        with tempfile.TemporaryDirectory() as path:
            directory = Path(path)
            for i in range(20):
                health.persist(directory, {'i': i}, limit=50)
            self.assertEqual(json.loads((directory / 'status.json').read_text()), {'i': 19})
            self.assertLessEqual(sum(p.stat().st_size for p in directory.glob('events*')), 150)
            self.assertFalse((directory / 'status.partial').exists())

    def test_orders_depleted_alert_and_recovery(self):
        now, probes = self.fixture()
        db = probes['database']['value']
        db['open_ready'] = 1000
        db['asking_recent'] = 40
        self.assertNotIn('orders_depleted', health.assess(probes, now=now)['alerts'])
        # Quiet fleet (< 3 asking) never alerts even at 0 ready rows.
        db['open_ready'] = 0
        db['asking_recent'] = 2
        self.assertIsNone(health.assess(probes, now=now)['orders_depleted_since'])
        # Low runway (< 1000) alerts after 5 minutes, not immediately.
        db['open_ready'] = 400
        db['asking_recent'] = 40
        first = health.assess(probes, now=now)
        self.assertNotIn('orders_depleted', first['alerts'])
        self.assertIsNotNone(first['orders_depleted_since'])
        later = health.assess(probes, first, now + 301)
        self.assertIn('orders_depleted', later['alerts'])
        # Completely empty queue (0 ready) alerts after 1 minute.
        db['open_ready'] = 0
        empty_first = health.assess(probes, now=now)
        self.assertNotIn('orders_depleted', empty_first['alerts'])
        self.assertIn('orders_depleted', health.assess(probes, empty_first, now + 61)['alerts'])
        # Recovery clears the timestamp and alert.
        db['open_ready'] = 1000
        recovered = health.assess(probes, later, now + 360)
        self.assertNotIn('orders_depleted', recovered['alerts'])
        self.assertIsNone(recovered['orders_depleted_since'])

    def test_dispatch_check_catches_order_depletion(self):
        now = 1800000000
        base = {'at': health.instant(now), 'orders': [{'kind': '20', 'total': 5000, 'dispatched': 100}],
                'now': {'window_seconds': 600, 'asking': 40, 'held': 100, 'answered': 1200, 'starved': False, 'depleted': False}}
        ok, msg = dispatch.assess_demand(base, now_ts=now)
        self.assertTrue(ok, msg)
        # Explicit depleted flag fails.
        low = copy.deepcopy(base)
        low['orders'] = [{'kind': '00', 'total': 20, 'dispatched': 15}, {'kind': 'riven_gain', 'total': 50000, 'dispatched': 0}]
        low['now']['depleted'] = True
        ok, msg = dispatch.assess_demand(low, now_ts=now)
        self.assertFalse(ok)
        self.assertIn('orders_depleted', msg)
        # Fallback without explicit depleted key also fails when waiting < floor (riven_gain ignored).
        del low['now']['depleted']
        ok, msg = dispatch.assess_demand(low, now_ts=now)
        self.assertFalse(ok)
        self.assertIn('orders_depleted', msg)
        # Quiet fleet (< 3 asking) does not fail fallback.
        low['now']['asking'] = 2
        ok, msg = dispatch.assess_demand(low, now_ts=now)
        self.assertTrue(ok, msg)


if __name__ == '__main__':
    unittest.main()
