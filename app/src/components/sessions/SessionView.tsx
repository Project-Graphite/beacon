import { useEffect, useRef, useState } from 'react';
import { cachedDetail, getDetail, type PendingDecision, type Session, type SessionDetail } from '../../beacon';
import { useAccountCount } from '../../hooks/useAccountCount';
import { accountTag } from '../../lib/accounts.ts';
import { errorText } from '../../lib/format.ts';
import { reservedDetailHeight } from '../../lib/steps.ts';
import type { JumpReport } from '../../lib/jump.ts';
import type { ResolutionNotice } from '../../lib/queue.ts';
import {
  canJump,
  metaItems,
  needsInput,
  providerLabel,
  sessionTitle,
  statePhrase,
  surface,
  taskProgress,
  TONE_CLASSES,
} from '../../lib/sessions.ts';
import { ActivityList } from './ActivityList';
import { Avatar } from './Avatar';
import { CardActions } from './CardActions';
import { CommandBlock } from '../ui/CommandBlock';
import { IconButton } from '../ui/IconButton';
import { PlanList } from './PlanList';
import { ProgressBar } from './ProgressBar';
import { PromptBox } from './PromptBox';
import { RequestCard } from '../requests/RequestCard';
import { SessionActions } from './SessionActions';
import { SessionDetails } from './SessionDetails';
import { SessionTabs } from './SessionTabs';

interface SessionViewProps {
  session: Session;
  tabs: Session[];
  pending: PendingDecision[];
  notices: ResolutionNotice[];
  currentId: number | null;
  queueSize: number;
  keys: Map<number, (key: string) => void> | null;
  globalSnoozedUntil: number | null;
  moreOpen: boolean;
  onToggleMore: () => void;
  onBack: () => void;
  onSwitch: (sessionId: string) => void;
  onJump: () => void;
  onCrossOff: () => void;
  onJumpReport: (report: JumpReport) => void;
  run: (action: Promise<unknown>) => void;
}

const DETAIL_REFRESH_MS = 500;

export function SessionView({
  session,
  tabs,
  pending,
  notices,
  currentId,
  queueSize,
  keys,
  globalSnoozedUntil,
  moreOpen,
  onToggleMore,
  onBack,
  onSwitch,
  onJump,
  onCrossOff,
  onJumpReport,
  run,
}: SessionViewProps) {
  const [detail, setDetail] = useState<SessionDetail | null>(() => cachedDetail(session.session_id));
  const [failure, setFailure] = useState<string | null>(null);
  const fetchedAt = useRef(0);

  useEffect(() => {
    let current = true;
    const wait = cachedDetail(session.session_id) ? Math.max(0, fetchedAt.current + DETAIL_REFRESH_MS - Date.now()) : 0;
    const timer = window.setTimeout(() => {
      fetchedAt.current = Date.now();
      getDetail(session.session_id).then(
        (loaded) => {
          if (!current) return;
          setDetail(loaded);
          setFailure(null);
        },
        (error) => current && setFailure(errorText(error)),
      );
    }, wait);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [session.session_id, session.event_count]);

  const account = accountTag(session, useAccountCount());
  const phrase = statePhrase(session);
  const reserved = detail ? 0 : reservedDetailHeight(session);
  const meta = metaItems(session);
  const facts = [
    <span key="state" className={TONE_CLASSES[phrase.tone]}>
      {phrase.text}
    </span>,
    session.project && <span key="project">{session.project}</span>,
    session.branch && (
      <span key="branch" title="Branch" className="font-mono">
        {session.branch}
      </span>
    ),
    session.entrypoint && <span key="surface">{surface(session).label}</span>,
    account && (
      <span key="account" title="Claude account">
        {account}
      </span>
    ),
  ].filter(Boolean);

  return (
    <div>
      <div className="flex h-11 items-center gap-1 border-b border-line-soft px-2">
        <IconButton icon="chevron" iconClassName="rotate-180" title="Back to sessions" onClick={onBack} />
        <SessionTabs tabs={tabs} currentId={session.session_id} onSwitch={onSwitch} />
        <SessionActions requestPending={pending.length > 0} onJump={canJump(session) ? onJump : undefined} onCrossOff={onCrossOff} />
      </div>
      <div className="space-y-5 px-4 pt-4 pb-4">
        <header className="space-y-3">
          <div className="flex items-center gap-3">
            <Avatar session={session} size="header" />
            <div className="min-w-0 flex-1">
              <h2 title={sessionTitle(session)} className="line-clamp-2 text-title font-semibold text-balance text-ink">
                {sessionTitle(session)}
              </h2>
              <p className="mt-0.5 text-secondary font-medium text-ink">{providerLabel(session)}</p>
              <p className="mt-0.5 truncate text-secondary text-muted">
                {facts.map((fact, index) => (
                  <span key={index}>
                    {index > 0 && ' · '}
                    {fact}
                  </span>
                ))}
              </p>
            </div>
          </div>
          {session.tasks_created > 0 && (
            <div>
              <p className="flex items-baseline gap-1.5 text-secondary">
                <span className="shrink-0 text-muted tabular-nums">
                  {session.tasks_completed}/{session.tasks_created}
                </span>
                <span className="min-w-0 truncate text-ink">{session.task_current}</span>
              </p>
              <ProgressBar
                fraction={taskProgress(session)}
                alert={needsInput(session)}
                className="mt-1 h-[3px] rounded-full"
              />
            </div>
          )}
          {meta.length > 0 && (
            <p className="truncate text-micro text-faint tabular-nums">
              {meta.map((item, index) => (
                <span key={item.text} title={item.title}>
                  {index > 0 && ' · '}
                  {item.text}
                </span>
              ))}
            </p>
          )}
          <CardActions session={session} globalSnoozedUntil={globalSnoozedUntil} run={run} />
          {notices.map((notice) => (
            <p key={notice.id} role="status" className="origin-top-left animate-appear text-micro text-muted">
              {notice.text}
            </p>
          ))}
        </header>
        {pending.map((request) => (
          <RequestCard
            key={request.id}
            request={request}
            marked={queueSize > 1 && request.id === currentId}
            currentId={currentId}
            keys={keys}
            onJump={onJump}
          />
        ))}
        {session.state === 'needs_mcp_input' && (
          <div className="rounded-card border border-line bg-raised p-3 shadow-card">
            <p className="text-secondary text-ink">{session.mcp_request?.server || 'An MCP server'} is asking for input</p>
            {session.mcp_request?.message && (
              <p className="mt-0.5 text-secondary text-muted [overflow-wrap:anywhere]">{session.mcp_request.message}</p>
            )}
            <p className="mt-1 text-micro text-muted">Answer in the session window: Beacon does not answer MCP forms.</p>
          </div>
        )}
        {session.command_current && (
          <section>
            <h3 className="text-micro font-medium text-faint">Terminal</h3>
            <CommandBlock command={session.command_current} live />
          </section>
        )}
        {reserved > 0 && <div aria-hidden="true" style={{ height: reserved }} />}
        {detail && detail.tasks.length > 0 && <PlanList tasks={detail.tasks} />}
        {failure && <p className="text-micro text-danger">Cannot load details: {failure}</p>}
        {detail && detail.steps.length > 0 && <ActivityList steps={detail.steps} />}
        <PromptBox session={session} onJumpReport={onJumpReport} />
        <SessionDetails session={session} detail={detail} open={moreOpen} onToggle={onToggleMore} />
      </div>
    </div>
  );
}
