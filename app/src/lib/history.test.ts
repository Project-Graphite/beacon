import assert from 'node:assert/strict';
import { test } from 'node:test';
import { at, entry } from './history.fixture.ts';
import { dayLabel, entryDuration, entryProvider, filterHistory, groupByDay, matchesHistory } from './history.ts';

const NOW = at(11, 9);

test('a search matches every word in the title, project, branch, path, account, agent or last message', () => {
  const found = entry({ cwd: 'C:/work/beacon', account: 'personal' });
  for (const query of ['build', 'BEACON', 'main', 'work', 'personal', 'claude', 'green', 'fix pipeline']) {
    assert.ok(matchesHistory(found, query), query);
  }
  for (const query of ['deploy', 'fix deploy']) assert.ok(!matchesHistory(found, query), query);
  assert.ok(matchesHistory(entry({ project: null, branch: undefined }), 'fix'));
});

test('an empty search keeps every entry and a search keeps the matching ones in order', () => {
  const entries = [entry({ session_id: 'a' }), entry({ session_id: 'b', title: 'Write docs', last_message: null }), entry({ session_id: 'c' })];
  assert.equal(filterHistory(entries, '  '), entries);
  assert.deepEqual(filterHistory(entries, 'docs').map((each) => each.session_id), ['b']);
  assert.deepEqual(filterHistory(entries, 'fix').map((each) => each.session_id), ['a', 'c']);
});

test('entries group by the local day they ended, newest first', () => {
  const groups = groupByDay(
    [
      entry({ session_id: 'old', ended_ms: at(10, 2) }),
      entry({ session_id: 'early', ended_ms: at(11, 9, 1) }),
      entry({ session_id: 'yesterday', ended_ms: at(11, 8, 23) }),
      entry({ session_id: 'late', ended_ms: at(11, 9, 22) }),
    ],
    NOW,
  );
  assert.deepEqual(groups.map((group) => group.label), ['Today', 'Yesterday', 'Mon 2 Nov']);
  assert.deepEqual(groups[0].entries.map((each) => each.session_id), ['late', 'early']);
  assert.equal(groupByDay([], NOW).length, 0);
});

test('day labels name today, yesterday and then the date, with the year only when it differs', () => {
  assert.equal(dayLabel(at(11, 9, 0), NOW), 'Today');
  assert.equal(dayLabel(at(11, 8, 0), NOW), 'Yesterday');
  assert.equal(dayLabel(at(0, 5, 0), NOW), 'Mon 5 Jan');
  assert.equal(dayLabel(new Date(2025, 11, 25).getTime(), NOW), 'Thu 25 Dec 2025');
});

test('durations and providers read from the entry', () => {
  assert.equal(entryDuration(entry()), 3_600_000);
  assert.equal(entryDuration(entry({ ended_ms: 0 })), 0);
  assert.equal(entryProvider(entry()), 'Claude Code');
  assert.equal(entryProvider(entry({ provider: 'external', session_id: 'agent:my-agent:1' })), 'my-agent');
  assert.equal(entryProvider(entry({ provider: 'codex' })), 'Codex');
});
