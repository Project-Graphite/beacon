import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AlertEntry } from '../beacon';
import { alertKey, alertTarget, alertTime, alertTone } from './alerts.ts';

const now = new Date(2026, 10, 20, 10, 0).getTime();

const entry: AlertEntry = {
  t_ms: new Date(2026, 10, 20, 9, 41).getTime(),
  kind: 'permission',
  session_id: 'abc',
  session: 'beacon',
  what: 'needs permission',
  detail: 'Bash: npm test',
};

test('alerts that need you are amber, failures red, finished green and a stall quiet', () => {
  assert.equal(alertTone('permission'), 'wip');
  assert.equal(alertTone('plan'), 'wip');
  assert.equal(alertTone('error'), 'danger');
  assert.equal(alertTone('usage'), 'danger');
  assert.equal(alertTone('done'), 'live');
  assert.equal(alertTone('stalled'), 'muted');
});

test('today shows the clock and an earlier day names the weekday', () => {
  assert.equal(alertTime(entry, now), '09:41');
  assert.equal(alertTime({ ...entry, t_ms: new Date(2026, 10, 19, 22, 5).getTime() }, now), 'Thu 22:05');
});

test('an alert opens its session only while the panel still knows it', () => {
  assert.equal(alertTarget(entry, new Set(['abc'])), 'abc');
  assert.equal(alertTarget(entry, new Set(['other'])), null);
  assert.equal(alertTarget({ ...entry, session_id: null, kind: 'usage' }, new Set(['abc'])), null);
});

test('two alerts at the same moment from different sessions have different keys', () => {
  assert.notEqual(alertKey(entry), alertKey({ ...entry, session_id: 'def' }));
  assert.notEqual(alertKey({ ...entry, session_id: null, what: '5-hour usage at 80%' }), alertKey({ ...entry, session_id: null, what: '7-day usage at 80%' }));
});
