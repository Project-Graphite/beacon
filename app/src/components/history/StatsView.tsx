import { useMemo } from 'react';
import type { HistoryEntry } from '../../beacon';
import { formatCost } from '../../lib/cost.ts';
import { formatDuration, formatTokens } from '../../lib/format.ts';
import { dayLabel } from '../../lib/history.ts';
import { computeStats, type DayStat, type ProjectStat, type StatsRange } from '../../lib/stats.ts';
import { EmptyState } from '../ui/EmptyState';

const PROJECTS_SHOWN = 6;

const Dot = ({ className }: { className: string }) => <span aria-hidden="true" className={`size-1.5 rounded-full ${className}`} />;

const dayTitle = (day: DayStat, now: number) =>
  `${dayLabel(day.start, now)}: ${formatDuration(day.working_ms)} working, ${formatDuration(day.waiting_ms)} waiting on you, ${day.sessions} ${day.sessions === 1 ? 'session' : 'sessions'}`;

const axisLabel = (day: DayStat, index: number, range: StatsRange) =>
  range === 7
    ? new Date(day.start).toLocaleDateString(undefined, { weekday: 'short' })
    : (range - 1 - index) % 7 === 0
      ? String(new Date(day.start).getDate())
      : '';

function Split({ working, waiting }: { working: number; waiting: number }) {
  const total = working + waiting;
  return (
    <>
      <span style={{ width: `${total === 0 ? 0 : (working / total) * 100}%` }} className="bg-ink/75" />
      <span style={{ width: `${total === 0 ? 0 : (waiting / total) * 100}%` }} className="bg-wip" />
    </>
  );
}

function Projects({ projects }: { projects: ProjectStat[] }) {
  const longest = Math.max(1, ...projects.map((project) => project.working_ms + project.waiting_ms));
  return (
    <section aria-label="Projects">
      <h3 className="mb-1 text-micro font-medium text-faint">Projects</h3>
      <ul>
        {projects.slice(0, PROJECTS_SHOWN).map((project, index) => (
          <li key={project.project} className="py-1.5">
            <div className="flex items-baseline justify-between gap-3">
              <span className="min-w-0 truncate text-ink">{project.project}</span>
              <span className="shrink-0 text-secondary text-muted tabular-nums">{project.cost > 0 ? formatCost(project.cost) : ''}</span>
            </div>
            <div className="mt-1 h-1.5 rounded-full bg-surface">
              <div
                style={{ width: `${((project.working_ms + project.waiting_ms) / longest) * 100}%`, animationDelay: `${index * 45}ms` }}
                className="flex h-full origin-left animate-bar-run overflow-hidden rounded-full"
              >
                <Split working={project.working_ms} waiting={project.waiting_ms} />
              </div>
            </div>
            <p className="mt-1 truncate text-micro text-faint tabular-nums">
              {project.sessions} {project.sessions === 1 ? 'session' : 'sessions'} · {formatDuration(project.working_ms)} working ·{' '}
              {formatDuration(project.waiting_ms)} waiting
              {project.tokens > 0 && ` · ${formatTokens(project.tokens)} tokens`}
            </p>
          </li>
        ))}
      </ul>
      {projects.length > PROJECTS_SHOWN && (
        <p className="mt-1 text-micro text-faint">+{projects.length - PROJECTS_SHOWN} more projects</p>
      )}
    </section>
  );
}

export function StatsView({ entries, range, now }: { entries: HistoryEntry[]; range: StatsRange; now: number }) {
  const stats = useMemo(() => computeStats(entries, range, now), [entries, range, now]);
  const { totals, days } = stats;
  if (totals.sessions === 0) {
    return <EmptyState title={`No sessions in the last ${range} days`} detail="Sessions that ended in this period are counted here." />;
  }
  const tiles: [string, string][] = [
    ['Working', formatDuration(totals.working_ms)],
    ['Waiting', formatDuration(totals.waiting_ms)],
    ['Sessions', String(totals.sessions)],
    ...(totals.cost > 0 ? ([['Cost', formatCost(totals.cost)]] as [string, string][]) : []),
  ];
  const step = range === 7 ? 40 : 14;
  return (
    <div key={range} className="animate-appear space-y-5 px-4 py-4">
      <dl className="grid grid-flow-col auto-cols-fr gap-3">
        {tiles.map(([label, value]) => (
          <div key={label} className="min-w-0">
            <dt className="truncate text-micro text-faint">{label}</dt>
            <dd className="truncate text-title text-ink tabular-nums">{value}</dd>
          </div>
        ))}
      </dl>
      <section aria-label="Time per day">
        <div className="mb-1 flex items-center justify-between">
          <h3 className="text-micro font-medium text-faint">Per day</h3>
          <p className="flex gap-3 text-micro text-muted">
            <span className="flex items-center gap-1.5">
              <Dot className="bg-ink/75" />
              Working
            </span>
            <span className="flex items-center gap-1.5">
              <Dot className="bg-wip" />
              Waiting on you
            </span>
          </p>
        </div>
        <div
          role="img"
          aria-label={`Working and waiting time for each of the last ${range} days. ${formatDuration(totals.working_ms)} working and ${formatDuration(totals.waiting_ms)} waiting on you in total.`}
          className="flex h-20 items-end gap-[3px]"
        >
          {days.map((day, index) => {
            const total = day.working_ms + day.waiting_ms;
            return (
              <div key={day.start} title={dayTitle(day, now)} className="flex h-full min-w-0 flex-1 items-end">
                {total === 0 ? (
                  <div className="h-px w-full bg-line" />
                ) : (
                  <div
                    style={{ height: `${Math.max(6, (total / stats.busiest_ms) * 100)}%`, animationDelay: `${index * step}ms` }}
                    className="flex w-full origin-bottom animate-bar-rise flex-col-reverse overflow-hidden rounded-mark"
                  >
                    <span style={{ flex: `${day.working_ms} 1 0` }} className="min-h-0 bg-ink/75" />
                    <span style={{ flex: `${day.waiting_ms} 1 0` }} className="min-h-0 bg-wip" />
                  </div>
                )}
              </div>
            );
          })}
        </div>
        <div aria-hidden="true" className="mt-1 flex gap-[3px]">
          {days.map((day, index) => (
            <span key={day.start} className="min-w-0 flex-1 text-center text-micro whitespace-nowrap text-faint">
              {axisLabel(day, index, range)}
            </span>
          ))}
        </div>
      </section>
      <Projects projects={stats.projects} />
    </div>
  );
}
