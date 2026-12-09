import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AwaySettings } from '../beacon';
import { AWAY_IDLE_CHOICES, awaySummary } from './away.ts';

const away: AwaySettings = { enabled: true, service: 'ntfy', url: 'https://ntfy.sh/x', has_token: false, idle_minutes: 5 };

test('the summary says off, or the service and how long you must be away', () => {
  assert.equal(awaySummary(null), '');
  assert.equal(awaySummary({ ...away, enabled: false }), 'Off');
  assert.equal(awaySummary(away), 'ntfy · after 5 minutes idle or locked');
  assert.equal(awaySummary({ ...away, service: 'webhook', idle_minutes: 1 }), 'Webhook · after 1 minute idle or locked');
});

test('the idle choices match the ones the app accepts', () => {
  assert.deepEqual(
    AWAY_IDLE_CHOICES.map((choice) => choice.value),
    [1, 2, 5, 10, 15, 30],
  );
});
