"""Drive the shipped CLI binary for candidate identity and a public frozen fixture."""
from __future__ import annotations

import json
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class CandidateCliTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build = subprocess.run(
            ['cargo', 'build', '-p', 'pine-cli', '--message-format=json'],
            cwd=ROOT, text=True, capture_output=True, check=True,
        )
        artifacts = [json.loads(line) for line in build.stdout.splitlines() if line.startswith('{')]
        cls.binary = Path(next(
            a['executable'] for a in artifacts
            if a.get('executable') and a.get('target', {}).get('name') == 'pine-compat'
        ))

    def test_realtime_replay_example(self):
        example = ROOT / 'docs/examples/realtime'
        output = subprocess.check_output([
            str(self.binary), 'run-realtime-updates', str(example / 'orders.pine'),
            '--bars', str(example / 'history.csv'),
            '--execution-times', str(example / 'clocks.txt'),
            '--updates', str(example / 'updates.json'),
            '--strategy-properties', str(example / 'properties.json'),
        ], cwd=ROOT)
        result = json.loads(output)
        self.assertEqual([o['price'] for o in result['strategy']['orders']], [100, 106, 108])
        self.assertEqual([p['values'][-1] for p in result['plots']], [4, 2, 1, 180000])

    def test_nested_calls_fit_the_cli_stack_in_each_execution_mode(self):
        # Run the actual binary: the Rust test harness gives workers a
        # different stack from the Windows executable's main thread.
        expr = 'math.abs(' * 18 + 'close' + ')' * 18
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / 'nested.pine'
            source.write_text(
                f'//@version=6\nindicator("Nested calls")\nplot({expr})\n',
                encoding='utf-8',
            )
            for mode in ('run', 'run-incremental', 'run-realtime-history', 'run-realtime-forming'):
                with self.subTest(mode=mode):
                    result = subprocess.run(
                        [str(self.binary), mode, str(source), '--bars',
                         str(ROOT / 'tests/fixtures/runtime/bars.csv')],
                        cwd=ROOT, text=True, capture_output=True, check=True,
                    )
                    self.assertEqual(json.loads(result.stdout)['plots'][0]['values'], [1, 2, 3, 4])

    def test_forming_orders_see_the_supplied_open_before_the_final_close(self):
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / 'opening.pine'
            source.write_text(
                '//@version=6\nstrategy("Opening tick")\n'
                'if bar_index == 0\n    strategy.entry("L", strategy.long, qty=1, limit=110)\n'
                'plot(strategy.position_size)\n', encoding='utf-8',
            )
            bars = Path(folder) / 'bars.csv'
            bars.write_text(
                'time,open,high,low,close,volume\n'
                '1,120,120,120,120,1\n2,100,115,99,104,10\n', encoding='utf-8',
            )
            for mode in ('run', 'run-realtime-history', 'run-realtime-forming'):
                result = subprocess.run(
                    [str(self.binary), mode, str(source), '--bars', str(bars)],
                    cwd=ROOT, text=True, capture_output=True, check=True,
                )
                strategy = json.loads(result.stdout)['strategy']
                self.assertEqual([order['price'] for order in strategy['orders']], [100], mode)
                self.assertEqual(strategy['position'][-1]['avgPrice'], 100, mode)

    def test_version_and_public_macd_fixture_are_stable_across_launches(self):
        version = subprocess.run(
            [str(self.binary), '--version'], cwd=ROOT, text=True, capture_output=True, check=True,
        )
        self.assertEqual(version.stdout.strip(), 'pine-compat 0.5.0')
        args = [
            str(self.binary), 'run',
            str(ROOT / 'tests/fixtures/runtime/macd.pine'),
            '--bars', str(ROOT / 'tests/fixtures/runtime/bars.csv'),
        ]
        first = subprocess.run(args, cwd=ROOT, text=True, capture_output=True, check=True)
        second = subprocess.run(args, cwd=ROOT, text=True, capture_output=True, check=True)
        self.assertEqual(first.stdout, second.stdout)
        payload = json.loads(first.stdout)
        expected = json.loads((ROOT / 'tests/snapshots/runtime_macd.json').read_text(encoding='utf-8'))
        self.assertEqual(payload['schemaVersion'], 9)
        self.assertEqual(payload['plots'][0]['values'], expected['plots'][0]['values'])
        incremental = subprocess.run(
            [str(self.binary), 'run-incremental',
             str(ROOT / 'tests/fixtures/runtime/macd.pine'),
             '--bars', str(ROOT / 'tests/fixtures/runtime/bars.csv')],
            cwd=ROOT, text=True, capture_output=True, check=True,
        )
        self.assertEqual(json.loads(incremental.stdout)['plots'][0]['values'], payload['plots'][0]['values'])

    def test_observed_updates_and_strategy_properties_on_the_shipped_cli(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            source, history, updates, settings = [base / f for f in (
                'chart.pine', 'bars.csv', 'updates.json', 'properties.json'
            )]
            source.write_text('''//@version=6
strategy("Timeline", initial_capital=1000)
if barstate.isrealtime and barstate.isnew
    strategy.entry("A",strategy.long,qty=1)
plot(strategy.initial_capital)
plot(last_bar_index)
plot(barstate.islastconfirmedhistory ? 1 : 0)
''', encoding='utf-8')
            history.write_text('time,open,high,low,close,volume\n0,9,9,9,9,1\n', encoding='utf-8')
            settings.write_text('{"initialCapital":3000,"calcOnEveryTick":true}', encoding='utf-8')
            updates.write_text(json.dumps({'schemaVersion': 1, 'updates': [
                {'kind': 'forming', 'bar': dict(time=60000, open=10, high=10, low=10, close=10, volume=0)},
                {'kind': 'forming', 'bar': dict(time=60000, open=10, high=11, low=10, close=11, volume=1)},
                {'kind': 'confirmed', 'bar': dict(time=60000, open=10, high=13, low=10, close=13, volume=2)},
            ]}), encoding='utf-8')

            def invoke(mode, *args, success=True):
                result = subprocess.run(
                    [str(self.binary), mode, str(source), *map(str, args)],
                    cwd=ROOT, text=True, capture_output=True,
                )
                self.assertEqual(result.returncode == 0, success, result.stderr)
                return json.loads(result.stdout) if success else result.stderr

            props = ['--strategy-properties', settings]
            feed = ['--bars', history, '--updates', updates]
            self.assertTrue(invoke('requirements', *props)['execution']['calcOnEveryTick'])
            self.assertFalse(invoke('requirements')['execution']['calcOnEveryTick'])
            actual = invoke('run-realtime-updates', *feed, *props)
            self.assertEqual([p['values'] for p in actual['plots']], [[3000, 3000], [1, 1], [1, 0]])
            self.assertEqual([o['price'] for o in actual['strategy']['orders']], [11])
            self.assertEqual(invoke('run-realtime-updates', *feed)['strategy']['orders'], [])
            for mode in ['run', 'run-incremental', 'run-realtime-history', 'run-realtime-forming']:
                self.assertEqual(invoke(mode, '--bars', history, *props)['plots'][0]['values'], [3000])
            invoke('run', *feed, success=False)
            invoke('run-realtime-updates', '--bars', history, success=False)
            invoke('run-realtime-updates', *feed, '--updates', updates, success=False)
            invoke('requirements', *props, *props, success=False)
            settings.write_text('{"calcOnEveryTick":"false"}', encoding='utf-8')
            invoke('run-realtime-updates', *feed, *props, success=False)


if __name__ == '__main__':
    unittest.main()
