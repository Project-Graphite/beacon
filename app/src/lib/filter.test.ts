import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Session } from '../beacon';
import { filterSessions, highlightParts, isFiltering, matchDetail, matchesQuery } from './filter.ts';
import { withDefaults } from './sessions.ts';

const session = (session_id: string, fields: Partial<Session> = {}): Session =>
  withDefaults({
    session_id,
    state: 'idle',
    overlays: { compacting: false, subagents: 0, background_tasks: 0 },
    last_event_ms: 0,
    event_count: 0,
    tasks_created: 0,
    tasks_completed: 0,
    ...fields,
  });

const api = session('a', { title: 'Fix login', project: 'billing-api', cwd: 'C:\work\billing-api', branch: 'feat/oauth' });
const web = session('b', { title: 'Landing page', project: 'website', branch: 'main', provider: 'codex' });
const sessions = [api, web];

test('an empty or blank query keeps every session', () => {
  assert.equal(isFiltering(''), false);
  assert.equal(isFiltering('  '), false);
  assert.equal(filterSessions(sessions, ' '), sessions);
});

test('a query matches title, project, path, branch and provider, ignoring case', () => {
  assert.deepEqual(filterSessions(sessions, 'LOGIN'), [api]);
  assert.deepEqual(filterSessions(sessions, 'website'), [web]);
  assert.deepEqual(filterSessions(sessions, 'work\billing'), [api]);
  assert.deepEqual(filterSessions(sessions, 'oauth'), [api]);
  assert.deepEqual(filterSessions(sessions, 'codex'), [web]);
  assert.deepEqual(filterSessions(sessions, 'nothing'), []);
});

test('every word of the query has to match, in any field', () => {
  assert.deepEqual(filterSessions(sessions, 'login oauth'), [api]);
  assert.deepEqual(filterSessions(sessions, 'login main'), []);
  assert.equal(matchesQuery(web, 'page codex main'), true);
});

test('the account of a session is searched when it has one', () => {
  const account = session('c', { title: 'x', ...({ account: 'work@example.com' } as object) });
  assert.deepEqual(filterSessions([account, api], 'example.com'), [account]);
});

test('a match outside what the row shows is reported with its field', () => {
  assert.deepEqual(matchDetail(api, 'oauth'), { label: 'branch', text: 'feat/oauth' });
  assert.deepEqual(matchDetail(api, 'billing'), { label: 'project', text: 'billing-api' });
  assert.equal(matchDetail(api, 'login'), null);
  assert.equal(matchDetail(api, 'claude'), null);
  assert.equal(matchDetail(api, ''), null);
  assert.equal(matchDetail(api, 'zzz'), null);
});

test('highlight parts cover the text and mark every match, merging overlaps', () => {
  assert.deepEqual(highlightParts('Fix login', 'LOG'), [
    { text: 'Fix ', match: false },
    { text: 'log', match: true },
    { text: 'in', match: false },
  ]);
  assert.deepEqual(highlightParts('abcabc', 'ab bc'), [{ text: 'abcabc', match: true }]);
  assert.deepEqual(highlightParts('plain', ''), [{ text: 'plain', match: false }]);
  assert.deepEqual(highlightParts('plain', 'zzz'), [{ text: 'plain', match: false }]);
  assert.deepEqual(highlightParts('', 'a'), []);
});
