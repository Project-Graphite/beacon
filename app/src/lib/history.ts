import type { HistoryEntry } from '../beacon';
import { PROVIDER_LABELS } from './sessions.ts';

export const HISTORY_LIMIT = 2000;

const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

export interface DayGroup {
  start: number;
  label: string;
  entries: HistoryEntry[];
}

export const dayStart = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

export const entryProvider = (entry: HistoryEntry) =>
  entry.provider === 'external' ? entry.session_id.split(':')[1] || 'External agent' : PROVIDER_LABELS[entry.provider];

export const entryDuration = (entry: HistoryEntry) => Math.max(0, entry.ended_ms - entry.started_ms);

export const entryProject = (entry: HistoryEntry) => entry.project || 'No project';

const terms = (query: string) => query.toLowerCase().split(/\s+/).filter(Boolean);

export function matchesHistory(entry: HistoryEntry, query: string): boolean {
  const haystack = [
    entry.title,
    entryProvider(entry),
    entry.project,
    entry.branch,
    entry.cwd,
    entry.account,
    entry.last_message,
  ]
    .join('\n')
    .toLowerCase();
  return terms(query).every((term) => haystack.includes(term));
}

export const filterHistory = (entries: HistoryEntry[], query: string): HistoryEntry[] =>
  terms(query).length === 0 ? entries : entries.filter((entry) => matchesHistory(entry, query));

export function dayLabel(start: number, now: number): string {
  const today = dayStart(now);
  if (start === today) return 'Today';
  if (start === dayStart(today - 1)) return 'Yesterday';
  const date = new Date(start);
  const year = date.getFullYear() === new Date(now).getFullYear() ? '' : ` ${date.getFullYear()}`;
  return `${WEEKDAYS[date.getDay()]} ${date.getDate()} ${MONTHS[date.getMonth()]}${year}`;
}

export function groupByDay(entries: HistoryEntry[], now: number): DayGroup[] {
  const groups: DayGroup[] = [];
  for (const entry of [...entries].sort((a, b) => b.ended_ms - a.ended_ms)) {
    const start = dayStart(entry.ended_ms);
    const last = groups.at(-1);
    if (last?.start === start) last.entries.push(entry);
    else groups.push({ start, label: dayLabel(start, now), entries: [entry] });
  }
  return groups;
}
