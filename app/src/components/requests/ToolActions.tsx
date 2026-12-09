import { useEffect, useState } from 'react';
import type { Decision, PendingDecision } from '../../beacon';
import { useArmed } from '../../hooks/useArmed.ts';
import { suggestedRule } from '../../lib/rules.ts';
import { FilledButton } from '../ui/FilledButton';
import { JumpButton } from './JumpButton';
import { KeyHint } from './KeyHint';
import { MessageField } from './MessageField';
import { OutlineButton } from '../ui/OutlineButton';
import { RuleEditor } from './RuleEditor';
import { TextButton } from '../ui/TextButton';

interface ToolActionsProps {
  request: PendingDecision;
  destructive: boolean;
  currentId: number | null;
  sending: boolean;
  keys: Map<number, (key: string) => void> | null;
  send: (decision: Decision) => void;
  onJump: () => void;
}

export function ToolActions({ request, destructive, currentId, sending, keys, send, onJump }: ToolActionsProps) {
  const [mode, setMode] = useState<'buttons' | 'rule' | 'message'>('buttons');
  const [armed, allow] = useArmed(currentId, destructive, () => send({ type: 'allow' }));
  const [more, setMore] = useState(false);

  useEffect(() => {
    if (!keys) return;
    keys.set(request.id, (key) => {
      if (mode !== 'buttons' || sending) return;
      if (key === 'a') allow();
      if (key === 'd') send({ type: 'deny' });
      if (key === 'm') setMode('message');
    });
    return () => void keys.delete(request.id);
  });

  if (mode === 'rule') {
    const suggestion = suggestedRule(request.tool_name, request.permission_suggestions);
    return (
      <RuleEditor
        initialRule={suggestion.text}
        initialDestination={suggestion.destination}
        disabled={sending}
        onSave={(update) => send({ type: 'allow_always', permissions: [update] })}
        onCancel={() => setMode('buttons')}
      />
    );
  }
  if (mode === 'message') {
    return (
      <MessageField
        label="Message for Claude"
        placeholder="Why not, or what to do instead"
        sendLabel="Deny"
        disabled={sending}
        onSend={(message) => send({ type: 'deny', message })}
        onCancel={() => setMode('buttons')}
      />
    );
  }
  return (
    <>
      <div className="mt-2 flex flex-wrap items-center gap-1.5">
        <FilledButton danger={armed} disabled={sending} onClick={allow}>
          {armed ? 'Press again to allow' : 'Allow'}
          <KeyHint shortcut="A" />
        </FilledButton>
        <OutlineButton disabled={sending} onClick={() => send({ type: 'deny' })}>
          Deny
          <KeyHint shortcut="D" />
        </OutlineButton>
        <OutlineButton disabled={sending} onClick={() => setMode('message')}>
          Deny with message
          <KeyHint shortcut="M" />
        </OutlineButton>
      </div>
      <div className="mt-1.5 flex flex-wrap items-center gap-x-4">
        {!destructive && (
          <TextButton disabled={sending} onClick={() => setMode('rule')}>
            Always allow…
          </TextButton>
        )}
        {more ? (
          <TextButton disabled={sending} onClick={() => send({ type: 'deny_and_stop' })}>
            <span className="text-danger">Deny and stop Claude</span>
          </TextButton>
        ) : (
          <TextButton disabled={sending} onClick={() => setMore(true)}>
            More
          </TextButton>
        )}
        <JumpButton quiet shortcut onJump={onJump} />
      </div>
    </>
  );
}
