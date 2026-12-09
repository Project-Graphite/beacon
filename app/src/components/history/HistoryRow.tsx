import { useId } from 'react';
import type { HistoryEntry } from '../../beacon';
import { clockTime, formatDuration, formatTokens } from '../../lib/format.ts';
import { formatCost } from '../../lib/cost.ts';
import { entryDuration, entryProvider } from '../../lib/history.ts';
import { Collapse } from '../ui/Collapse';
import { Highlight } from '../ui/Highlight';
import { OutlineButton } from '../ui/OutlineButton';

interface HistoryRowProps {
  entry: HistoryEntry;
  query: string;
  open: boolean;
  openable: boolean;
  onToggle: () => void;
  onOpen: () => void;
  onShowTranscript: (path: string) => void;
}

export function HistoryRow({ entry, query, open, openable, onToggle, onOpen, onShowTranscript }: HistoryRowProps) {
  const body = useId();
  const tracked = entry.working_ms + entry.waiting_ms;
  const meta = [entry.project, entry.branch, entryProvider(entry), entry.account].filter(Boolean).join(' · ');
  return (
    <li className="border-t border-line-soft first:border-t-0">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={body}
        onClick={onToggle}
        className="press flex min-h-12 w-full items-center gap-3 px-4 py-2 text-left transition-colors duration-150 ease-settle -outline-offset-2 hover:bg-surface"
      >
        <span className="min-w-0 flex-1">
          <span className="block truncate text-ink">
            <Highlight text={entry.title} query={query} />
          </span>
          <span className="block truncate text-secondary text-muted">
            <Highlight text={meta} query={query} />
          </span>
        </span>
        <span className="shrink-0 text-right">
          <span className="block text-secondary text-ink tabular-nums">{formatDuration(entryDuration(entry))}</span>
          <span className="block text-micro text-faint tabular-nums">{clockTime(entry.ended_ms)}</span>
        </span>
      </button>
      <Collapse id={body} open={open}>
        <div className="space-y-2.5 px-4 pb-3">
          {entry.last_message && (
            <p className="line-clamp-4 text-secondary text-muted [overflow-wrap:anywhere]">
              <Highlight text={entry.last_message} query={query} />
            </p>
          )}
          {tracked > 0 && (
            <div>
              <div className="flex h-1.5 overflow-hidden rounded-full bg-surface">
                <span style={{ width: `${(entry.working_ms / tracked) * 100}%` }} className="bg-ink/75" />
                <span style={{ width: `${(entry.waiting_ms / tracked) * 100}%` }} className="bg-wip" />
              </div>
              <p className="mt-1 flex gap-3 text-micro text-muted tabular-nums">
                <span className="flex items-center gap-1.5">
                  <span aria-hidden="true" className="size-1.5 rounded-full bg-ink/75" />
                  Working {formatDuration(entry.working_ms)}
                </span>
                <span className="flex items-center gap-1.5">
                  <span aria-hidden="true" className="size-1.5 rounded-full bg-wip" />
                  Waiting on you {formatDuration(entry.waiting_ms)}
                </span>
              </p>
            </div>
          )}
          <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-0.5 text-secondary">
            <dt className="text-muted">Time</dt>
            <dd className="text-ink tabular-nums">
              {clockTime(entry.started_ms)} to {clockTime(entry.ended_ms)}
            </dd>
            {entry.tokens > 0 && (
              <>
                <dt className="text-muted">Tokens</dt>
                <dd className="text-ink tabular-nums">{formatTokens(entry.tokens)}</dd>
              </>
            )}
            {entry.cost_usd != null && entry.cost_usd > 0 && (
              <>
                <dt className="text-muted">Cost</dt>
                <dd className="text-ink tabular-nums">{formatCost(entry.cost_usd)}</dd>
              </>
            )}
            {entry.cwd && (
              <>
                <dt className="text-muted">Folder</dt>
                <dd title={entry.cwd} className="truncate text-ink">
                  {entry.cwd}
                </dd>
              </>
            )}
          </dl>
          {(openable || entry.transcript_path) && (
            <div className="flex gap-2">
              {openable && (
                <OutlineButton compact onClick={onOpen}>
                  Open details
                </OutlineButton>
              )}
              {entry.transcript_path && (
                <OutlineButton compact onClick={() => onShowTranscript(entry.transcript_path!)}>
                  Show transcript
                </OutlineButton>
              )}
            </div>
          )}
        </div>
      </Collapse>
    </li>
  );
}
