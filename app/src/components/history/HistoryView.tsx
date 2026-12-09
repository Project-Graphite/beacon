import { useEffect, useId, useMemo, useState } from 'react';
import { cachedHistory, getHistory, showTranscript, type HistoryEntry } from '../../beacon';
import { errorText } from '../../lib/format.ts';
import { filterHistory, groupByDay, HISTORY_LIMIT } from '../../lib/history.ts';
import { STATS_RANGES, type StatsRange } from '../../lib/stats.ts';
import { EmptyState } from '../ui/EmptyState';
import { HistoryRow } from './HistoryRow';
import { Icon } from '../ui/Icon';
import { IconButton } from '../ui/IconButton';
import { OutlineButton } from '../ui/OutlineButton';
import { SegmentedControl } from '../ui/SegmentedControl';
import { StatsView } from './StatsView';

type Tab = 'sessions' | 'stats';

const TABS = [
  { value: 'sessions', label: 'Sessions' },
  { value: 'stats', label: 'Stats' },
] as const;
const RANGES = STATS_RANGES.map((days) => ({ value: days, label: `${days} days` }));

interface HistoryViewProps {
  version: number;
  canOpen: (sessionId: string) => boolean;
  onOpen: (sessionId: string) => void;
  run: (action: Promise<unknown>) => void;
}

const rowKey = (entry: HistoryEntry) => `${entry.session_id}:${entry.ended_ms}`;

export function HistoryView({ version, canOpen, onOpen, run }: HistoryViewProps) {
  const id = useId();
  const [entries, setEntries] = useState<HistoryEntry[] | null>(cachedHistory);
  const [error, setError] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [tab, setTab] = useState<Tab>('sessions');
  const [range, setRange] = useState<StatsRange>(7);
  const [query, setQuery] = useState('');
  const [openKey, setOpenKey] = useState<string | null>(null);
  const [now] = useState(Date.now);

  useEffect(() => {
    let current = true;
    getHistory(HISTORY_LIMIT).then(
      (loaded) => {
        if (!current) return;
        setEntries(loaded);
        setError(null);
      },
      (failure) => current && setError(errorText(failure)),
    );
    return () => {
      current = false;
    };
  }, [version, attempt]);

  const shown = useMemo(() => filterHistory(entries ?? [], query), [entries, query]);
  const groups = useMemo(() => groupByDay(shown, now), [shown, now]);
  const searching = query.trim() !== '';

  const body = () => {
    if (entries === null && error) {
      return (
        <EmptyState title="Could not load the history" detail={error}>
          <OutlineButton onClick={() => setAttempt((count) => count + 1)}>Try again</OutlineButton>
        </EmptyState>
      );
    }
    if (entries === null) return <p className="animate-appear px-4 py-6 text-center text-secondary text-muted">Loading history</p>;
    if (tab === 'stats') return <StatsView entries={entries} range={range} now={now} />;
    if (entries.length === 0) return <EmptyState title="No history yet" detail="Sessions are saved here once they end." />;
    if (shown.length === 0) return <EmptyState title="No sessions match" detail={`Nothing in the history matches "${query.trim()}".`} />;
    return groups.map((group) => (
      <section key={group.start} aria-label={group.label}>
        <h2 className="px-4 pt-3 pb-1 text-micro font-medium text-faint">{group.label}</h2>
        <ul>
          {group.entries.map((entry) => (
            <HistoryRow
              key={rowKey(entry)}
              entry={entry}
              query={query}
              open={openKey === rowKey(entry)}
              openable={canOpen(entry.session_id)}
              onToggle={() => setOpenKey((open) => (open === rowKey(entry) ? null : rowKey(entry)))}
              onOpen={() => onOpen(entry.session_id)}
              onShowTranscript={(path) => run(showTranscript(path))}
            />
          ))}
        </ul>
      </section>
    ));
  };

  return (
    <section aria-label="Session history">
      <div className="sticky top-0 z-10 bg-paper">
        <div className="flex min-h-11 items-center justify-between gap-3 border-b border-line-soft px-4">
          <span id={`${id}tab`} className="sr-only">
            History view
          </span>
          <SegmentedControl field={{ id: `${id}tabs`, labelId: `${id}tab`, helpId: undefined }} choices={[...TABS]} value={tab} onChange={setTab} />
          {tab === 'stats' ? (
            <>
              <span id={`${id}range`} className="sr-only">
                Period
              </span>
              <SegmentedControl field={{ id: `${id}ranges`, labelId: `${id}range`, helpId: undefined }} choices={RANGES} value={range} onChange={setRange} />
            </>
          ) : (
            entries && (
              <span role="status" className="text-micro text-faint tabular-nums">
                {searching ? `${shown.length} of ${entries.length}` : entries.length} {entries.length === 1 ? 'session' : 'sessions'}
              </span>
            )
          )}
        </div>
        {tab === 'sessions' && (
          <div className="flex h-10 items-center gap-2 border-b border-line-soft pr-2 pl-4">
            <Icon name="search" className="size-4 shrink-0 text-faint" />
            <input
              type="text"
              role="searchbox"
              value={query}
              placeholder="Search the history"
              aria-label="Search the history"
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Escape' && query !== '') {
                  event.stopPropagation();
                  setQuery('');
                }
              }}
              className="min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-faint"
            />
            {searching && <IconButton icon="cross" title="Clear search" onClick={() => setQuery('')} />}
          </div>
        )}
      </div>
      {error && entries !== null && (
        <p role="alert" className="px-4 py-2 text-secondary text-danger [overflow-wrap:anywhere]">
          {error}
        </p>
      )}
      {body()}
    </section>
  );
}
