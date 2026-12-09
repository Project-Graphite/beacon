import type { ReactNode } from 'react';
import type { Session } from '../../beacon';
import { bulkActions, type SessionGroup } from '../../lib/sessions.ts';
import { FoldedGroup } from './FoldedGroup';
import { TextButton } from '../ui/TextButton';

interface SessionListProps {
  groups: SessionGroup[];
  background: Session[];
  backgroundOpen: boolean;
  onToggleBackground: () => void;
  ended: Session[];
  endedCount: number;
  crossed: Session[];
  endedOpen: boolean;
  endedLoading: boolean;
  crossedOpen: boolean;
  filtering: boolean;
  waiting: ReadonlySet<string>;
  onAcknowledgeAll: (sessionIds: string[]) => void;
  onHideAll: (sessionIds: string[]) => void;
  onToggleEnded: () => void;
  onToggleCrossed: () => void;
  renderRow: (session: Session) => ReactNode;
  renderCrossedRow: (session: Session) => ReactNode;
}

export function SessionList({
  groups,
  background,
  backgroundOpen,
  onToggleBackground,
  ended,
  endedCount,
  crossed,
  endedOpen,
  endedLoading,
  crossedOpen,
  filtering,
  waiting,
  onAcknowledgeAll,
  onHideAll,
  onToggleEnded,
  onToggleCrossed,
  renderRow,
  renderCrossedRow,
}: SessionListProps) {
  const hideEnded = bulkActions(ended, waiting).hide;
  return (
    <ul aria-label="Sessions" className="session-list">
      {groups.flatMap((group) => {
        const bulk = bulkActions(group.sessions, waiting);
        return [
          (groups.length > 1 || bulk.acknowledge.length > 0 || bulk.hide.length > 0) && (
            <li key={`group-${group.label}`} data-group data-motion={`group:${group.label}`} className="flex items-center justify-between gap-3 px-4 pt-3 pb-1">
              <h2 className="text-micro font-medium text-faint">{group.label}</h2>
              <span className="flex items-center gap-3 text-micro">
                {bulk.acknowledge.length > 0 && (
                  <TextButton title={`Acknowledge ${bulk.acknowledge.length} sessions`} onClick={() => onAcknowledgeAll(bulk.acknowledge)}>
                    Acknowledge all
                  </TextButton>
                )}
                {bulk.hide.length > 0 && (
                  <TextButton title={`Hide ${bulk.hide.length} finished sessions`} onClick={() => onHideAll(bulk.hide)}>
                    Hide finished
                  </TextButton>
                )}
              </span>
            </li>
          ),
          ...group.sessions.map(renderRow),
        ];
      })}
      {background.length > 0 && (
        <FoldedGroup
          key="background"
          motionId="background"
          label={`Background (${background.length})`}
          open={backgroundOpen}
          onToggle={onToggleBackground}
        >
          {background.map(renderRow)}
        </FoldedGroup>
      )}
      {endedCount > 0 && (!filtering || ended.length > 0) && (
        <FoldedGroup
          key="ended"
          motionId="ended"
          label={`Ended (${filtering ? ended.length : endedCount})`}
          open={endedOpen}
          onToggle={onToggleEnded}
          action={
            hideEnded.length > 0 && (
              <TextButton title={`Hide ${hideEnded.length} finished sessions`} onClick={() => onHideAll(hideEnded)}>
                Hide finished
              </TextButton>
            )
          }
        >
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
