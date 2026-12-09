import { memo } from 'react';
import type { PendingDecision, Session } from '../beacon';
import type { ResolutionNotice } from '../lib/queue.ts';
import { sameProps } from '../lib/reuse.ts';
import { canJump, cardId, needsInput, providerLabel, rowLine, sessionTitle, taskProgress, TONE_CLASSES } from '../lib/sessions.ts';
import { Avatar } from './Avatar';
import { ProgressBar } from './ProgressBar';
import { RequestRow } from './RequestRow';
import { SessionActions } from './SessionActions';
import { StepLabel } from './StepLabel';
import { TextButton } from './TextButton';
import { TurnTime } from './TurnTime';

interface SessionRowProps {
  session: Session;
  pending: PendingDecision[];
  notices: ResolutionNotice[];
  currentId: number | null;
  queueSize: number;
  keys: Map<number, (key: string) => void> | null;
  selected: boolean;
  crossedOff: boolean;
  onOpen: (sessionId: string) => Promise<void>;
  onJump: (sessionId: string) => void;
  onCrossOff: (sessionId: string) => void;
  onRestore: (sessionId: string) => void;
}

export const SessionRow = memo(function SessionRow({
  session,
  pending,
  notices,
  currentId,
  queueSize,
  keys,
  selected,
  crossedOff,
  onOpen,
  onJump,
  onCrossOff,
  onRestore,
}: SessionRowProps) {
  const line = rowLine(session);
  const alert = needsInput(session);
  const openThis = () => onOpen(session.session_id);
  const Body = crossedOff ? 'div' : 'button';

  return (
    <li
      id={cardId(session.session_id)}
      data-motion={session.session_id}
      aria-current={selected || undefined}
      className={`relative ${selected ? 'before:absolute before:inset-y-3 before:left-0 before:z-10 before:w-[3px] before:rounded-r-full before:bg-ink' : ''}`}
    >
      <div
        className={`relative transition-colors duration-150 ease-settle ${crossedOff ? 'opacity-45' : alert ? `hover:bg-wip-tint/[0.11] ${selected ? 'bg-wip-tint/[0.11]' : 'bg-wip-tint/[0.07]'}` : 'hover:bg-surface'} ${selected && !alert ? 'bg-surface' : ''}`}
      >
        <span data-flash aria-hidden="true" className="pointer-events-none absolute inset-0 bg-ink/8 opacity-0" />
        <div className="relative flex h-[56px] items-center gap-2 pr-2.5">
          <Body
            type={crossedOff ? undefined : 'button'}
            onClick={crossedOff ? undefined : () => void openThis()}
            className="flex h-full min-w-0 flex-1 items-center gap-3 pr-1 pl-4 text-left focus-visible:outline-offset-[-3px]"
          >
            <Avatar session={session} size="row" />
            <span className="min-w-0 flex-1">
              <span className="flex items-baseline gap-2">
                <span className="min-w-0 flex-1 truncate font-medium text-ink">{sessionTitle(session)}</span>
                <TurnTime session={session} />
              </span>
              <span className="flex items-baseline gap-2 text-secondary">
                <span title={providerLabel(session)} className="max-w-[50%] shrink-0 truncate font-medium text-muted">{providerLabel(session)}</span>
                <span className={`min-w-0 truncate border-l border-line pl-2 ${line.kind === 'state' ? TONE_CLASSES[line.tone] : 'text-muted'}`}>
                  {line.kind === 'tasks' ? (
                    <>
                      <span className="tabular-nums">{line.count}</span> {line.text}
                    </>
                  ) : line.kind === 'step' ? (
                    <StepLabel label={line.text} />
                  ) : (
                    line.text
                  )}
                </span>
              </span>
            </span>
          </Body>
          {crossedOff ? (
            <TextButton title="Show it in the list again" onClick={() => onRestore(session.session_id)}>
              Show
            </TextButton>
          ) : (
            <SessionActions
              requestPending={pending.length > 0}
              onJump={canJump(session) ? () => onJump(session.session_id) : undefined}
              onCrossOff={() => onCrossOff(session.session_id)}
            />
          )}
        </div>
        {pending.map((request) => (
          <RequestRow
            key={request.id}
            request={request}
            marked={queueSize > 1 && request.id === currentId}
            currentId={currentId}
            keys={keys}
            onOpen={openThis}
          />
        ))}
        {notices.map((notice) => (
          <p key={notice.id} role="status" className="origin-top-left animate-appear pr-4 pb-2.5 pl-[56px] text-secondary text-muted">
            {notice.text}
          </p>
        ))}
        {session.tasks_created > 0 && (
          <ProgressBar
            fraction={taskProgress(session)}
            alert={alert}
            className="absolute right-2.5 bottom-1 left-[56px] h-0.5 rounded-full"
          />
        )}
      </div>
    </li>
  );
}, sameProps);
