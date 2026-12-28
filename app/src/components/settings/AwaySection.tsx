import { useEffect, useState } from 'react';
import { getAway, setAway, testAway, type AwayChange, type AwaySettings } from '../../beacon';
import { AWAY_IDLE_CHOICES, AWAY_SERVICES, AWAY_URL_HELP, awaySummary } from '../../lib/away.ts';
import { errorText } from '../../lib/format.ts';
import { labelOf } from '../../lib/settings.ts';
import { OutlineButton } from '../ui/OutlineButton';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Select } from './Select';
import { FIELD, SettingsRow } from './SettingsRow';
import { SettingsSection } from './SettingsSection';
import { Switch } from './Switch';
import { TextButton } from '../ui/TextButton';

interface AwaySectionProps {
  open: boolean;
  onToggle: () => void;
}

type TestState = 'idle' | 'sending' | 'sent';

export function AwaySection({ open, onToggle }: AwaySectionProps) {
  const [away, setSaved] = useState<AwaySettings | null>(null);
  const [urlDraft, setUrlDraft] = useState<string | null>(null);
  const [tokenDraft, setTokenDraft] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [test, setTest] = useState<TestState>('idle');

  useEffect(() => {
    getAway().then(setSaved, (failure) => setError(errorText(failure)));
  }, []);

  const save = (change: AwayChange) =>
    setAway(change).then(
      (saved) => {
        setSaved(saved);
        setError(null);
        setTest('idle');
      },
      (failure) => setError(errorText(failure)),
    );

  const commitUrl = () => {
    if (urlDraft === null) return;
    if (urlDraft.trim() !== away?.url) void save({ url: urlDraft });
    setUrlDraft(null);
  };

  const commitToken = () => {
    if (tokenDraft.trim() === '') return;
    void save({ token: tokenDraft }).then(() => setTokenDraft(''));
  };

  const sendTest = () => {
    setTest('sending');
    setError(null);
    testAway().then(
      () => setTest('sent'),
      (failure) => {
        setTest('idle');
        setError(errorText(failure));
      },
    );
  };

  return (
    <SettingsSection label="Away alerts" summary={awaySummary(away)} open={open} onToggle={onToggle} error={error}>
      <SettingsRow
        label="Push when away"
        help="Sends a push notification when a session needs you while you are idle or your screen is locked."
        disabled={!away}
      >
        {(field) => <Switch field={field} checked={away?.enabled ?? false} disabled={!away} onChange={(enabled) => void save({ enabled })} />}
      </SettingsRow>
      <SettingsRow label="Service" help="ntfy sends a push notification to a topic. Webhook sends a JSON POST request." disabled={!away}>
        {(field) => (
          <SegmentedControl
            field={field}
            choices={AWAY_SERVICES}
            value={away?.service ?? 'ntfy'}
            disabled={!away}
            onChange={(service) => void save({ service })}
          />
        )}
      </SettingsRow>
      <SettingsRow label="URL" help={AWAY_URL_HELP[away?.service ?? 'ntfy']} disabled={!away}>
        {(field) => (
          <input
            id={field.id}
            aria-describedby={field.helpId}
            type="url"
            spellCheck={false}
            autoComplete="off"
            disabled={!away}
            placeholder={away?.service === 'webhook' ? 'https://example.com/hook' : 'https://ntfy.sh/my-topic'}
            value={urlDraft ?? away?.url ?? ''}
            onChange={(event) => setUrlDraft(event.target.value)}
            onBlur={commitUrl}
            onKeyDown={(event) => {
              if (event.key === 'Enter') commitUrl();
              if (event.key === 'Escape') setUrlDraft(null);
            }}
            className={`${FIELD} min-w-0 flex-1 basis-40`}
          />
        )}
      </SettingsRow>
      <SettingsRow label="Token" help="Sent as a bearer token. Stored on this PC only and never shown again." disabled={!away}>
        {(field) => (
          <span className="flex min-w-0 flex-1 basis-40 items-center justify-end gap-2">
            {away?.has_token && tokenDraft === '' && (
              <TextButton onClick={() => void save({ token: '' })}>Remove</TextButton>
            )}
            <input
              id={field.id}
              aria-describedby={field.helpId}
              type="password"
              autoComplete="off"
              disabled={!away}
              placeholder={away?.has_token ? 'Saved' : 'Optional'}
              value={tokenDraft}
              onChange={(event) => setTokenDraft(event.target.value)}
              onBlur={commitToken}
              onKeyDown={(event) => {
                if (event.key === 'Enter') commitToken();
                if (event.key === 'Escape') setTokenDraft('');
              }}
              className={`${FIELD} min-w-0 flex-1`}
            />
          </span>
        )}
      </SettingsRow>
      <SettingsRow label="Away after" help="Idle time before Beacon considers you away. A locked screen always counts." disabled={!away}>
        {(field) => (
          <Select
            field={field}
            choices={AWAY_IDLE_CHOICES}
            text={away ? labelOf(AWAY_IDLE_CHOICES, away.idle_minutes) : ''}
            selected={(minutes) => minutes === away?.idle_minutes}
            disabled={!away}
            onChoose={(idle_minutes) => void save({ idle_minutes })}
          />
        )}
      </SettingsRow>
      <SettingsRow label="Test" help="Sends a test alert using the saved settings." disabled={!away?.url}>
        {(field) => (
          <span className="flex items-center gap-2">
            {test === 'sent' && <span role="status" className="animate-appear text-secondary text-live">Sent</span>}
            <OutlineButton
              compact
              id={field.id}
              aria-describedby={field.helpId}
              aria-busy={test === 'sending'}
              disabled={!away?.url || test === 'sending'}
              onClick={sendTest}
            >
              {test === 'sending' ? 'Sending' : 'Send test'}
            </OutlineButton>
          </span>
        )}
      </SettingsRow>
    </SettingsSection>
  );
}
