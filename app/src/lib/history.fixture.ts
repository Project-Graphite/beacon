import type { HistoryEntry } from '../beacon';

export const at = (month: number, day: number, hour = 12) => new Date(2026, month, day, hour).getTime();

export const entry = (overrides: Partial<HistoryEntry> = {}): HistoryEntry => ({
  session_id: 's',
  provider: 'claude',
  title: 'Fix the build',
  project: 'beacon',
  branch: 'main',
  started_ms: at(11, 9, 10),
  ended_ms: at(11, 9, 11),
  working_ms: 1_800_000,
  waiting_ms: 600_000,
  tokens: 1000,
  cost_usd: 0.5,
  last_message: 'The pipeline is green again.',
  ...overrides,
});
