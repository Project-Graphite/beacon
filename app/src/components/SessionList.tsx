import type { ReactNode } from 'react';
import type { Session } from '../beacon';
import type { SessionGroup } from '../lib/sessions.ts';
import { FoldedGroup } from './FoldedGroup';

interface SessionListProps {
  groups: SessionGroup[];
  ended: Session[];
  endedCount: number;
  crossed: Session[];
  endedOpen: boolean;
  endedLoading: boolean;
  crossedOpen: boolean;
  onToggleEnded: () => void;
  onToggleCrossed: () => void;
  renderRow: (session: Session) => ReactNode;
  renderCrossedRow: (session: Session) => ReactNode;
}

export function SessionList({
  groups,
  ended,
  endedCount,
  crossed,
  endedOpen,
  endedLoading,
  crossedOpen,
  onToggleEnded,
  onToggleCrossed,
  renderRow,
  renderCrossedRow,
}: SessionListProps) {
  return (
    <ul aria-label="Sessions" className="session-list">
      {groups.flatMap((group) => [
        groups.length > 1 && (
          <li key={`group-${group.label}`} data-group data-motion={`group:${group.label}`} className="px-4 pt-3 pb-1">
            <h2 className="text-micro font-medium text-faint">{group.label}</h2>
          </li>
        ),
        ...group.sessions.map(renderRow),
      ])}
      {endedCount > 0 && (
        <FoldedGroup key="ended" motionId="ended" label={`Ended (${endedCount})`} open={endedOpen} onToggle={onToggleEnded}>
          {ended.map(renderRow)}
          {endedLoading && ended.length === 0 && (
            <li className="px-4 py-3 text-secondary text-muted"><span role="status">Loading history…</span></li>
          )}
        </FoldedGroup>
      )}
      {crossed.length > 0 && (
        <FoldedGroup
          key="crossed"
          motionId="crossed"
          label={`Hidden (${crossed.length})`}
          open={crossedOpen}
          onToggle={onToggleCrossed}
        >
          {crossed.map(renderCrossedRow)}
        </FoldedGroup>
      )}
    </ul>
  );
}
