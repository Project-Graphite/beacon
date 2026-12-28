import { memo, useState } from 'react';
import type { PendingDecision, Session } from '../../beacon';
import { matchDetail } from '../../lib/filter.ts';
import { useAccountCount } from '../../hooks/useAccountCount';
import { accountTag } from '../../lib/accounts.ts';
import { clockTime } from '../../lib/format.ts';
import { queuedPrompts, queuedTitle } from '../../lib/prompts.ts';
import type { ResolutionNotice } from '../../lib/queue.ts';
import { sameProps } from '../../lib/reuse.ts';
import { canJump, canSnooze, cardId, needsInput, providerLabel, rowLine, sessionTitle, snoozeUntil, taskProgress, TONE_CLASSES } from '../../lib/sessions.ts';
import { Avatar } from './Avatar';
import { Highlight } from '../ui/Highlight';
import { Icon } from '../ui/Icon';
import { ProgressBar } from './ProgressBar';
import { RequestRow } from '../requests/RequestRow';
import { RowSnoozeMenu } from './RowSnoozeMenu';
import { SessionActions } from './SessionActions';
import { StepLabel } from './StepLabel';
import { TextButton } from '../ui/TextButton';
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
  query: string;
  globalSnoozedUntil: number | null;
  onOpen: (sessionId: string) => Promise<void>;
  onJump: (sessionId: string) => void;
  onCrossOff: (sessionId: string) => void;
  onRestore: (sessionId: string) => void;
  onSnooze: (sessionId: string, minutes: number) => void;
  onClearSnooze: (sessionId: string | null) => void;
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
  query,
  globalSnoozedUntil,
  onOpen,
  onJump,
  onCrossOff,
  onRestore,
  onSnooze,
  onClearSnooze,
}: SessionRowProps) {
  const [snoozeOpen, setSnoozeOpen] = useState(false);
  const account = accountTag(session, useAccountCount());
  const line = rowLine(session);
  const alert = needsInput(session);
  const openThis = () => onOpen(session.session_id);
  const Body = crossedOff ? 'div' : 'button';
  const snoozedUntil = snoozeUntil(session, globalSnoozedUntil);
  const snoozable = !crossedOff && (canSnooze(session) || snoozedUntil !== null);
  const detail = matchDetail(session, query);
  const queued = queuedPrompts(session);

  return (
    <li
      id={cardId(session.session_id)}
      data-motion={session.session_id}
      aria-current={selected || undefined}
      onContextMenu={
        snoozable
          ? (event) => {
              event.preventDefault();
              setSnoozeOpen(true);
            }
          : undefined
      }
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
                <span className="min-w-0 flex-1 truncate font-medium text-ink">
                  <Highlight text={sessionTitle(session)} query={query} />
                </span>
                {snoozedUntil !== null && (
                  <span title={`Snoozed until ${clockTime(snoozedUntil)}`} className="shrink-0 animate-pop self-center text-wip">
                    <Icon name="bell-off" className="size-3.5" />
                  </span>
                )}
                {queued > 0 && (
                  <span
                    title={queuedTitle(session) ?? undefined}
                    aria-label={`${queued} queued ${queued === 1 ? 'prompt' : 'prompts'}`}
                    className="flex shrink-0 animate-pop items-center gap-1 self-center text-micro text-faint tabular-nums"
                  >
                    <span className="size-1.5 rounded-full bg-wip" />
                    {queued > 1 && queued}
                  </span>
                )}
                <TurnTime session={session} />
              </span>
              <span className="flex items-baseline gap-2 text-secondary">
                <span title={providerLabel(session)} className="max-w-[50%] shrink-0 truncate font-medium text-muted">
                  <Highlight text={providerLabel(session)} query={query} />
                </span>
                {account && (
                  <span title={`Claude account ${account}`} className="max-w-[30%] shrink-0 truncate rounded-field bg-surface px-1.5 text-micro text-muted">
                    {account}
                  </span>
                )}
                <span className={`min-w-0 truncate border-l border-line pl-2 ${line.kind === 'state' ? TONE_CLASSES[line.tone] : 'text-muted'}`}>
                  {detail ? (
                    <>
                      <span className="text-faint">{detail.label}</span> <Highlight text={detail.text} query={query} />
                    </>
                  ) : line.kind === 'tasks' ? (
                    <>
                      <span className="tabular-nums">{line.count}</span> {line.text}
                    </>
                  ) : line.kind === 'step' ? (
                    <StepLabel label={line.text} />
                  ) : (
                    line.text
                  )}
                  {snoozedUntil !== null && !detail && <span className="text-faint"> · snoozed until {clockTime(snoozedUntil)}</span>}
                </span>
              </span>
            </span>
          </Body>
          {crossedOff ? (
            <TextButton title="Show session in list again" onClick={() => onRestore(session.session_id)}>
              Show
            </TextButton>
          ) : (
            <SessionActions
              requestPending={pending.length > 0}
              snooze={
                snoozable && (
                  <RowSnoozeMenu
                    until={snoozedUntil}
                    open={snoozeOpen}
                    onOpenChange={setSnoozeOpen}
                    onSnooze={(minutes) => onSnooze(session.session_id, minutes)}
                    onClear={() => onClearSnooze(session.snoozed_until_ms === null ? null : session.session_id)}
                  />
                )
              }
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
