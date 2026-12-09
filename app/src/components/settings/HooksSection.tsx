import { useEffect, useState, type ReactNode } from 'react';
import { cachedHooksStatus, hooksApply, hooksPlan, hooksStatus, type BuiltInProvider, type HooksAction, type HooksStatus } from '../../beacon';
import { errorText } from '../../lib/format.ts';
import { PROVIDER_LABELS } from '../../lib/sessions.ts';
import { HOOKS_STATES, hooksButtons, splitPlan } from '../../lib/settings.ts';
import { DiffBlock } from '../ui/DiffBlock';
import { FilledButton } from '../ui/FilledButton';
import { OutlineButton } from '../ui/OutlineButton';
import { SettingsRow } from './SettingsRow';
import { SettingsSection } from './SettingsSection';

interface HooksSectionProps {
  provider: BuiltInProvider;
  account?: string;
  label?: string;
  children?: ReactNode;
  open: boolean;
  onToggle: () => void;
}

export function HooksSection({ provider, account, label, children, open, onToggle }: HooksSectionProps) {
  const [status, setStatus] = useState<HooksStatus | null>(() => cachedHooksStatus(provider, account));
  const [plan, setPlan] = useState<{ action: HooksAction; text: string } | null>(null);
  const [applied, setApplied] = useState<HooksAction | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const attempt = <T,>(work: Promise<T>, done: (value: T) => void) => {
    setBusy(true);
    setError(null);
    work.then(done, (failure) => setError(errorText(failure))).finally(() => setBusy(false));
  };

  useEffect(() => {
    attempt(hooksStatus(provider, account), setStatus);
  }, [provider, account]);

  const shownPlan = plan && splitPlan(plan.text);

  return (
    <SettingsSection
      label={label ?? PROVIDER_LABELS[provider]}
      summary={status ? HOOKS_STATES[status.state].label : ''}
      open={open}
      onToggle={onToggle}
      error={error}
    >
      {children}
      {status && (
        <>
          <SettingsRow label="Status" help={status.settings_path}>
            {(field) => (
              <span id={field.id} aria-describedby={field.helpId} className="flex shrink-0 items-center gap-1.5">
                <span className="flex items-center gap-1.5 text-secondary text-ink">
                  <span aria-hidden="true" className={`size-1.5 rounded-full ${HOOKS_STATES[status.state].dot}`} />
                  {HOOKS_STATES[status.state].label}
                </span>
                {!plan &&
                  hooksButtons(status.state).map(({ label, action }) => (
                    <OutlineButton
                      key={action}
                      compact
                      disabled={busy}
                      onClick={() =>
                        attempt(hooksPlan(provider, action, account), (text) => {
                          setApplied(null);
                          setPlan({ action, text });
                        })
                      }
                    >
                      {label}
                    </OutlineButton>
                  ))}
              </span>
            )}
          </SettingsRow>
          {status.problems.length + status.warnings.length > 0 && (
            <ul className="space-y-1 px-4 pb-2 text-secondary">
              {status.problems.map((problem) => (
                <li key={problem} className="break-words text-danger">
                  {problem}
                </li>
              ))}
              {status.warnings.map((warning) => (
                <li key={warning} className="break-words text-muted">
                  {warning}
                </li>
              ))}
            </ul>
          )}
          {plan && shownPlan && (
            <div className="px-4 pb-2.5">
              <div className="space-y-0.5 font-mono text-micro text-muted">
                {shownPlan.notes.map((note, index) => (
                  <p key={index} className="whitespace-pre-wrap wrap-anywhere">
                    {note}
                  </p>
                ))}
              </div>
              {shownPlan.diff.length > 0 && <DiffBlock lines={shownPlan.diff} />}
              <div className="mt-2.5 flex items-center gap-2">
                <FilledButton
                  autoFocus
                  disabled={busy}
                  onClick={() =>
                    attempt(hooksApply(provider, plan.action, account), (next) => {
                      setStatus(next);
                      setPlan(null);
                      setApplied(plan.action);
                    })
                  }
                >
                  Apply
                </FilledButton>
                <OutlineButton disabled={busy} onClick={() => setPlan(null)}>
                  Cancel
                </OutlineButton>
              </div>
            </div>
          )}
          {applied && (
            <p role="status" className="px-4 pb-2 text-secondary text-muted">
              {applied === 'uninstall'
                ? 'Beacon hooks removed.'
                : provider === 'claude'
                  ? 'Running Claude Code sessions pick up the change automatically.'
                  : `Open a new ${PROVIDER_LABELS[provider]} session to start monitoring.`}
            </p>
          )}
        </>
      )}
    </SettingsSection>
  );
}
