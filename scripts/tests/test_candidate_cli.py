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
        self.assertEqual(version.stdout.strip(), 'pine-compat 0.4.0')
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


if __name__ == '__main__':
    unittest.main()
