import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Session } from '../beacon';
import { costTitle, dayCost, formatCost } from './cost.ts';
import { withDefaults } from './sessions.ts';

const NOW = new Date(2026, 11, 9, 15, 0).getTime();
const TODAY = new Date(2026, 11, 9, 8, 0).getTime();
const YESTERDAY = new Date(2026, 11, 8, 23, 0).getTime();

const session = (session_id: string, cost: number | null, updated_ms: number, fields: Partial<Session> = {}): Session =>
  withDefaults({
    session_id,
    state: 'idle',
    overlays: { compacting: false, subagents: 0, background_tasks: 0 },
    last_event_ms: 0,
    event_count: 0,
    tasks_created: 0,
    tasks_completed: 0,
    usage: {
      input_tokens: 0,
      output_tokens: 0,
      cache_creation_tokens: 0,
      cache_read_tokens: 0,
      context_tokens: 0,
      subagent_tokens: 0,
      reported_cost_usd: cost,
      model: null,
      updated_ms,
      status: 'ok',
    },
    ...fields,
  });

test('there is no summary without any reported cost today', () => {
  assert.equal(dayCost([], NOW), null);
  assert.equal(dayCost([session('a', null, TODAY), session('b', 3, YESTERDAY), withDefaults({ ...session('c', 1, TODAY), usage: null })], NOW), null);
});

test('today\'s cost adds up per project and provider, biggest first', () => {
  const summary = dayCost(
    [
      session('a', 1.5, TODAY, { project: 'api' }),
      session('b', 0.25, TODAY, { project: 'api' }),
      session('c', 2, TODAY, { project: 'web', provider: 'codex' }),
      session('d', 0.1, TODAY),
      session('e', 9, YESTERDAY, { project: 'api' }),
    ],
    NOW,
  );
  assert.deepEqual(summary, {
    total: 3.85,
    lines: [
      { label: 'web · Codex', cost: 2 },
      { label: 'api · Claude Code', cost: 1.75 },
      { label: 'No project · Claude Code', cost: 0.1 },
    ],
  });
});

test('costs are formatted in dollars, with a floor for fractions of a cent', () => {
  assert.equal(formatCost(3.456), '$3.46');
  assert.equal(formatCost(0), '$0.00');
  assert.equal(formatCost(0.004), '<$0.01');
  assert.equal(costTitle({ total: 2, lines: [{ label: 'web · Codex', cost: 2 }] }), 'Reported cost today: $2.00\nweb · Codex  $2.00');
});
