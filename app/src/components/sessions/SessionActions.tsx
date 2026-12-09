import type { ReactNode } from 'react';
import { IconButton } from '../ui/IconButton';

interface SessionActionsProps {
  requestPending: boolean;
  snooze?: ReactNode;
  onJump?: () => void;
  onCrossOff: () => void;
}

export function SessionActions({ requestPending, snooze, onJump, onCrossOff }: SessionActionsProps) {
  return (
    <span className="flex shrink-0 items-center gap-0.5">
      {snooze}
      {onJump && <IconButton icon="arrow-out" title="Jump to window" onClick={onJump} />}
      <IconButton
        icon="cross"
        title={requestPending ? 'Answer the request first' : 'Hide until its next prompt or request'}
        disabled={requestPending}
        onClick={onCrossOff}
      />
    </span>
  );
}
