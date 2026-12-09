import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { AccountUsage, AccountView, Session } from '../beacon';
import { withDefaults, type WireSession } from './sessions.ts';
import { accountsSummary, accountTag, accountUsageText, folderDraft, freshestUsage, sharedNote } from './accounts.ts';

const usage = (fetched_ms: number | null, five: number | null = 40): AccountUsage => ({
  five_hour_percent: five,
  five_hour_resets_at: null,
  seven_day_percent: 10,
  seven_day_resets_at: null,
  fetched_ms,
  source: 'cache',
});

const view = (name: string, shared_with: string | null = null): AccountView => ({
  name,
  config_dir: `C:\\Users\\x\\.claude-profiles\\${name}`,
  custom: false,
  settings_path: `C:\\Users\\x\\.claude-profiles\\${name}\\settings.json`,
  shared_with,
  usage: null,
});

const session = (change: Partial<Session>): Session =>
  withDefaults({ session_id: 's1', state: 'idle', overlays: { compacting: false, subagents: 0, background_tasks: 0 }, ...change } as WireSession);

test('the account tag shows only for Claude sessions and only when more than one account exists', () => {
  assert.equal(accountTag(session({ account: 'Personal' }), 2), 'Personal');
  assert.equal(accountTag(session({ account: 'Personal' }), 1), null);
  assert.equal(accountTag(session({ account: 'Personal' }), 0), null);
  assert.equal(accountTag(session({ account: null }), 3), null);
  assert.equal(accountTag(session({ account: 'Personal', provider: 'codex' }), 3), null);
});

test('a probe replaces the cache only when it is at least as fresh', () => {
  const cached = usage(1000);
  assert.equal(freshestUsage(cached, null), cached);
  assert.equal(freshestUsage(null, null), null);
  assert.equal(freshestUsage(cached, usage(900)), cached);
  const probed = usage(2000, 55);
  assert.equal(freshestUsage(cached, probed), probed);
  assert.equal(freshestUsage(null, probed), probed);
});

test('usage text shows both windows or says there is none', () => {
  assert.equal(accountUsageText(usage(1)), '5h 40% · 7d 10%');
  assert.equal(accountUsageText(null), 'No usage yet');
  assert.equal(accountUsageText({ ...usage(1, null), seven_day_percent: null }), 'No usage yet');
});

test('the summary names a lone account and counts several', () => {
  assert.equal(accountsSummary([view('Default')]), 'Default');
  assert.equal(accountsSummary([view('Default'), view('Personal'), view('spare')]), '3 accounts');
});

test('a linked account explains that one install covers both', () => {
  assert.equal(sharedNote(view('Personal')), null);
  assert.equal(
    sharedNote(view('Personal', 'Default')),
    'Shares settings.json with Default: one install covers both.',
  );
});

test('a typed folder is trimmed and unquoted, and an empty one is nothing', () => {
  assert.equal(folderDraft('  "D:\\Work\\claude-work"  '), 'D:\\Work\\claude-work');
  assert.equal(folderDraft('D:\\x'), 'D:\\x');
  assert.equal(folderDraft('   '), null);
  assert.equal(folderDraft('""'), null);
});
