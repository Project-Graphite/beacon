import { Fragment } from 'react';
import type { AccountUsage, Session } from '../../beacon';
import { costTitle, formatCost, type CostSummary } from '../../lib/cost.ts';
import { summaryParts, type QueuePlace } from '../../lib/sessions.ts';
import { Icon } from '../ui/Icon';
import { RollingNumber } from './RollingNumber';
import { SnoozeMenu } from './SnoozeMenu';
import { UsageButton } from './UsageButton';

interface HeaderProps {
  sessions: Session[];
  accountUsage: AccountUsage | null;
  cost: CostSummary | null;
  snoozedUntil: number | null;
  queue: QueuePlace | null;
  soundsEnabled: boolean;
  settingsOpen: boolean;
  alertsOpen: boolean;
  historyOpen: boolean;
  pinned: boolean;
  onUnpin: () => void;
  onToggleSounds: () => void;
  onToggleSettings: () => void;
  onToggleAlerts: () => void;
  onToggleHistory: () => void;
  run: (action: Promise<unknown>) => void;
}

export function Header({
  sessions,
  accountUsage,
  cost,
  snoozedUntil,
  queue,
  soundsEnabled,
  settingsOpen,
  alertsOpen,
  historyOpen,
  pinned,
  onUnpin,
  onToggleSounds,
  onToggleSettings,
  onToggleAlerts,
  onToggleHistory,
  run,
}: HeaderProps) {
  const parts = summaryParts(sessions, queue);
  return (
    <header className="relative z-20 flex h-11 shrink-0 items-center gap-2 border-b border-line-soft pr-2 pl-4">
      <p
        title={queue && queue.total > 1 ? 'Tab and Shift+Tab move between requests' : undefined}
        className="min-w-0 truncate text-muted"
      >
        {parts.length === 0
          ? 'All quiet'
          : parts.map((part, index) => (
              <Fragment key={part.kind}>
                {index > 0 && <span className="text-faint"> · </span>}
                <span className={part.kind === 'request' ? undefined : 'text-ink'}>
                  <RollingNumber value={part.count} /> {part.text}
                </span>
              </Fragment>
            ))}
      </p>
      <div className="flex h-7 min-w-0 flex-1 flex-wrap justify-end overflow-hidden before:h-7">
        {cost && (
          <span
            title={costTitle(cost)}
            className="flex h-7 shrink-0 cursor-default items-center rounded-field px-2 text-micro text-muted tabular-nums hover:bg-surface hover:text-ink"
          >
            {formatCost(cost.total)}
          </span>
        )}
        {accountUsage && <UsageButton usage={accountUsage} />}
      </div>
      <div className="flex shrink-0 items-center gap-1">
        {pinned && (
          <button
            type="button"
            aria-label="Hide until the next session activity"
            title="Pinned during session activity. Click to hide until the next activity."
            onClick={onUnpin}
            className="press grid size-7 place-items-center rounded-field text-ink hover:bg-surface"
          >
            <Icon name="pin" />
          </button>
        )}
        <SnoozeMenu snoozedUntil={snoozedUntil} soundsEnabled={soundsEnabled} onToggleSounds={onToggleSounds} run={run} />
        <button
          type="button"
          aria-label="Recent alerts"
          aria-pressed={alertsOpen}
          title={alertsOpen ? 'Back to sessions' : 'Recent alerts'}
          onClick={onToggleAlerts}
          className={`press grid size-7 place-items-center rounded-field transition-[color,background-color] duration-200 ease-settle hover:bg-surface hover:text-ink ${alertsOpen ? 'bg-surface text-ink' : 'text-muted'}`}
        >
          <Icon name="history" />
        </button>
        <button
          type="button"
          aria-label="Session history"
          aria-pressed={historyOpen}
          title={historyOpen ? 'Back to sessions' : 'Session history and stats'}
          onClick={onToggleHistory}
          className={`press grid size-7 place-items-center rounded-field transition-[color,background-color] duration-200 ease-settle hover:bg-surface hover:text-ink ${historyOpen ? 'bg-surface text-ink' : 'text-muted'}`}
        >
          <Icon name="archive" />
        </button>
        <button
          type="button"
          aria-label="Settings"
          aria-pressed={settingsOpen}
          title={settingsOpen ? 'Back to sessions' : 'Settings'}
          onClick={onToggleSettings}
          className={`press grid size-7 place-items-center rounded-field transition-[color,background-color] duration-200 ease-settle hover:bg-surface hover:text-ink ${settingsOpen ? 'bg-surface text-ink' : 'text-muted'}`}
        >
          <Icon name="gear" className={`transition-[rotate] duration-200 ease-settle ${settingsOpen ? 'rotate-45' : ''}`} />
        </button>
      </div>
    </header>
  );
}
