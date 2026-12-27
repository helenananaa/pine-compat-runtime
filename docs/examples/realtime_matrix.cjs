'use strict';

// Receives the same inputs and independent ledger as realtime_matrix.py.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const pine = require(path.resolve(process.argv[2]));
const cases = JSON.parse(fs.readFileSync(0, 'utf8'));
const keys = ['time', 'open', 'high', 'low', 'close', 'volume'];
let observations = 0;
let retries = 0;

for (const test of cases) {
  const program = pine.compileScript(test.source);
  const configured = program.withStrategyProperties(JSON.stringify(test.properties));
  const session = configured.realtimeSession();
  const first = test.events[0];
  const csv = [keys.join(','), ...[...test.history, first.bar].map(
    row => keys.map(key => row[key]).join(',')
  )].join('\n');
  let live = session.seedOpen(csv, JSON.stringify({
    executionTimes: [...test.clocks, first.executionTime],
    openingUpdate: first.openingUpdate,
  }));
  const replica = session.replica();
  for (const [i, event] of test.events.entries()) {
    const target = test.expected[i];
    if (i > 0) {
      const method = event.kind === 'forming' ? 'applyFormingWithContext' : 'applyConfirmedWithContext';
      const apply = executionTime => session[method](JSON.stringify(event.bar), JSON.stringify({
        openingUpdate: event.openingUpdate, executionTime,
      }));
      if (target.retry) {
        assert.throws(() => apply(event.executionTime - 1), /rejected event/);
        assert.equal(session.result(), live);
        assert.equal(Number(session.revision), i);
        retries++;
      }
      replica.apply(apply(event.executionTime));
      live = session.result();
    }
    assert.equal(replica.result(), live);
    assert.equal(Number(session.revision), i + 1);
    const {plots, strategy} = JSON.parse(live);
    assert.deepEqual(plots.map(plot => plot.values.at(-1)), target.visible);
    assert.deepEqual(strategy.orders.map(order => order.price), target.prices);
    assert.equal(strategy.trades.length, target.closed);
    assert.equal(strategy.position.at(-1)?.size ?? 0, target.size);
    observations++;
  }
  assert.equal(session.confirmedBars, 11);
  replica.free();
  session.free();
  configured.free();
  program.free();
}

assert.deepEqual([cases.length, observations, retries], [64, 3136, 832]);
console.log(`WASM passed ${cases.length} cases, ${observations} updates and ${retries} retries`);
