import assert from 'node:assert/strict';
import { test } from 'node:test';
import { at, entry } from './history.fixture.ts';
import { computeStats } from './stats.ts';

const NOW = at(11, 9);

test('stats cover one slot per day ending today, oldest first', () => {
  const { days } = computeStats([], 7, NOW);
  assert.equal(days.length, 7);
  assert.equal(days[6].start, at(11, 9, 0));
  assert.equal(days[0].start, at(11, 3, 0));
  assert.equal(computeStats([], 30, NOW).days.length, 30);
});

test('time, sessions, cost and tokens add up per day and in total', () => {
  const stats = computeStats(
    [
      entry({ ended_ms: at(11, 9, 8), working_ms: 1000, waiting_ms: 500, cost_usd: 1, tokens: 10 }),
      entry({ ended_ms: at(11, 9, 20), working_ms: 2000, waiting_ms: 0, cost_usd: null, tokens: 5 }),
      entry({ ended_ms: at(11, 7, 9), working_ms: 4000, waiting_ms: 1000, cost_usd: 0.25, tokens: 1 }),
    ],
    7,
    NOW,
  );
  assert.deepEqual(stats.days[6], { start: at(11, 9, 0), working_ms: 3000, waiting_ms: 500, sessions: 2, cost: 1, tokens: 15 });
  assert.equal(stats.days[4].sessions, 1);
  assert.deepEqual(stats.totals, { working_ms: 7000, waiting_ms: 1500, sessions: 3, cost: 1.25, tokens: 16 });
  assert.equal(stats.busiest_ms, 5000);
});

test('sessions outside the range or in the future are left out', () => {
  const stats = computeStats(
    [entry({ ended_ms: at(11, 2, 12) }), entry({ ended_ms: at(11, 3, 0) }), entry({ ended_ms: at(11, 10, 1) })],
    7,
    NOW,
  );
  assert.equal(stats.totals.sessions, 1);
  assert.equal(computeStats([entry({ ended_ms: at(11, 2, 12) })], 30, NOW).totals.sessions, 1);
});

test('projects rank by cost, then by time, then by sessions, and unnamed ones are grouped', () => {
  const stats = computeStats(
    [
      entry({ project: 'cheap', cost_usd: 0.1, working_ms: 9000, waiting_ms: 0 }),
      entry({ project: 'costly', cost_usd: 2, working_ms: 1, waiting_ms: 0 }),
      entry({ project: 'costly', cost_usd: 1, working_ms: 1, waiting_ms: 0 }),
      entry({ project: null, cost_usd: null, working_ms: 5, waiting_ms: 0 }),
      entry({ project: '', cost_usd: null, working_ms: 5, waiting_ms: 0 }),
    ],
    7,
    NOW,
  );
  assert.deepEqual(stats.projects.map((project) => [project.project, project.sessions]), [
    ['costly', 2],
    ['cheap', 1],
    ['No project', 2],
  ]);
  assert.equal(stats.projects[0].cost, 3);
});
