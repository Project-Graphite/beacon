import type { HistoryEntry } from '../beacon';
import { dayStart, entryProject } from './history.ts';

export const STATS_RANGES = [7, 30] as const;
export type StatsRange = (typeof STATS_RANGES)[number];

export interface Totals {
  working_ms: number;
  waiting_ms: number;
  sessions: number;
  cost: number;
  tokens: number;
}

export interface DayStat extends Totals {
  start: number;
}

export interface ProjectStat extends Totals {
  project: string;
}

export interface Stats {
  days: DayStat[];
  projects: ProjectStat[];
  totals: Totals;
  busiest_ms: number;
}

const empty = (): Totals => ({ working_ms: 0, waiting_ms: 0, sessions: 0, cost: 0, tokens: 0 });

function add(totals: Totals, entry: HistoryEntry) {
  totals.working_ms += entry.working_ms;
  totals.waiting_ms += entry.waiting_ms;
  totals.sessions += 1;
  totals.cost += entry.cost_usd ?? 0;
  totals.tokens += entry.tokens;
}

export function computeStats(entries: HistoryEntry[], range: StatsRange, now: number): Stats {
  const today = new Date(now);
  today.setHours(0, 0, 0, 0);
  const days: DayStat[] = Array.from({ length: range }, (_, index) => {
    const day = new Date(today);
    day.setDate(day.getDate() - (range - 1 - index));
    return { start: day.getTime(), ...empty() };
  });
  const byStart = new Map(days.map((day) => [day.start, day]));
  const byProject = new Map<string, ProjectStat>();
  const totals = empty();
  for (const entry of entries) {
    const day = byStart.get(dayStart(entry.ended_ms));
    if (!day) continue;
    add(day, entry);
    add(totals, entry);
    const project = entryProject(entry);
    if (!byProject.has(project)) byProject.set(project, { project, ...empty() });
    add(byProject.get(project)!, entry);
  }
  const projects = [...byProject.values()].sort(
    (a, b) => b.cost - a.cost || b.working_ms + b.waiting_ms - (a.working_ms + a.waiting_ms) || b.sessions - a.sessions || a.project.localeCompare(b.project),
  );
  return {
    days,
    projects,
    totals,
    busiest_ms: Math.max(0, ...days.map((day) => day.working_ms + day.waiting_ms)),
  };
}
