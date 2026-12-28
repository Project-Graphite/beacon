import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AccountUsage } from '../beacon';
import { ringFraction, ringTitle, usageLabel, usageLevel, usageTitle } from './account.ts';

const now = new Date(2026, 10, 20, 10, 0).getTime();

const usage: AccountUsage = {
  five_hour_percent: 47.4,
  five_hour_resets_at: new Date(2026, 10, 20, 14, 30).toISOString(),
  seven_day_percent: 11.5,
  seven_day_resets_at: new Date(2026, 10, 26, 9, 0).toISOString(),
  fetched_ms: now - 192_000,
  source: 'cache',
};

test('the label shows both windows rounded and skips a missing one', () => {
  assert.equal(usageLabel(usage), '5h 47% · 7d 12%');
  assert.equal(usageLabel({ ...usage, seven_day_percent: null }), '5h 47%');
});

test('the title says how old the reading is, when windows reset and what refresh costs', () => {
  assert.equal(
    usageTitle(usage, now, null),
    'Updated 3m12s ago\n5h window resets 14:30\n7d window resets Thu 09:00\nRefresh (uses a small Haiku request)',
  );
  assert.equal(
    usageTitle({ ...usage, fetched_ms: null, five_hour_resets_at: null, seven_day_resets_at: null }, now, 'no claude'),
    'Last update time unknown\nRefresh failed: no claude\nRefresh (uses a small Haiku request)',
  );
});

test('the ring turns amber from 80% and red from 95% and stays quiet without a reading', () => {
  assert.equal(usageLevel(null), 'normal');
  assert.equal(usageLevel(79.9), 'normal');
  assert.equal(usageLevel(80), 'warning');
  assert.equal(usageLevel(94.9), 'warning');
  assert.equal(usageLevel(95), 'critical');
});

test('the ring fills in proportion and never leaves the circle', () => {
  assert.equal(ringFraction(null), 0);
  assert.equal(ringFraction(47.4), 0.474);
  assert.equal(ringFraction(130), 1);
  assert.equal(ringFraction(-5), 0);
});

test('the ring tooltip leads with the 7d value and keeps the usual title', () => {
  assert.equal(ringTitle(usage, now, null), `7d usage 12%\n${usageTitle(usage, now, null)}`);
  assert.equal(ringTitle({ ...usage, seven_day_percent: null }, now, null), usageTitle({ ...usage, seven_day_percent: null }, now, null));
});
