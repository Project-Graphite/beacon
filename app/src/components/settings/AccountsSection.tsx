import { useEffect, useState } from 'react';
import { accountsStatus, addAccount, probeAccountUsage, removeAccount, type AccountUsage, type AccountView } from '../../beacon';
import { setAccountCount } from '../../hooks/useAccountCount';
import { usageTitle } from '../../lib/account.ts';
import { accountsSummary, accountUsageText, folderDraft, freshestUsage, sharedNote } from '../../lib/accounts.ts';
import { errorText } from '../../lib/format.ts';
import { HooksSection } from './HooksSection';
import { OutlineButton } from '../ui/OutlineButton';
import { FIELD, SettingsRow } from './SettingsRow';
import { SettingsSection } from './SettingsSection';
import { TextButton } from '../ui/TextButton';

interface AccountsSectionProps {
  open: boolean;
  onToggle: () => void;
}

export function AccountsSection({ open, onToggle }: AccountsSectionProps) {
  const [accounts, setAccounts] = useState<AccountView[] | null>(null);
  const [expanded, setExpanded] = useState<string[]>([]);
  const [probed, setProbed] = useState<Record<string, AccountUsage>>({});
  const [refreshing, setRefreshing] = useState<string | null>(null);
  const [draft, setDraft] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const attempt = <T,>(work: Promise<T>, done: (value: T) => void) => {
    setBusy(true);
    setError(null);
    work.then(done, (failure) => setError(errorText(failure))).finally(() => setBusy(false));
  };

  const load = () =>
    attempt(accountsStatus(), (list) => {
      setAccounts(list);
      setAccountCount(list.length);
    });

  useEffect(() => {
    load();
  }, []);

  const toggle = (dir: string) => setExpanded((current) => (current.includes(dir) ? current.filter((item) => item !== dir) : [...current, dir]));

  const refresh = (dir: string) => {
    setRefreshing(dir);
    setError(null);
    probeAccountUsage(dir)
      .then((usage) => setProbed((current) => ({ ...current, [dir]: usage })))
      .catch((failure) => setError(errorText(failure)))
      .finally(() => setRefreshing(null));
  };

  const add = () => {
    const dir = folderDraft(draft);
    if (dir) {
      attempt(addAccount(dir), () => {
        setDraft('');
        load();
      });
    }
  };

  const details = (account: AccountView) => {
    const usage = freshestUsage(account.usage, probed[account.config_dir] ?? null);
    return (
      <>
        <SettingsRow
          label="Usage"
          help={usage ? usageTitle(usage, Date.now(), null) : 'Claude Code has not stored usage for this account yet. Refresh asks for a reading.'}
        >
          {(field) => (
            <span className="flex shrink-0 items-center gap-1.5">
              <span id={field.id} aria-describedby={field.helpId} className="text-secondary text-ink tabular-nums">
                {accountUsageText(usage)}
              </span>
              <OutlineButton
                compact
                disabled={refreshing !== null}
                aria-busy={refreshing === account.config_dir}
                title="Spends a small Haiku request"
                onClick={() => refresh(account.config_dir)}
              >
                Refresh
              </OutlineButton>
            </span>
          )}
        </SettingsRow>
        <SettingsRow label="Folder" help={account.config_dir}>
          {(field) => (
            <span className="flex min-w-0 items-center gap-2">
              <span id={field.id} aria-describedby={field.helpId} className="min-w-0 truncate font-mono text-micro text-muted">
                {account.config_dir}
              </span>
              {account.custom && (
                <TextButton disabled={busy} onClick={() => attempt(removeAccount(account.config_dir), load)}>
                  Remove
                </TextButton>
              )}
            </span>
          )}
        </SettingsRow>
      </>
    );
  };

  return (
    <SettingsSection label="Accounts" summary={accounts ? accountsSummary(accounts) : ''} open={open} onToggle={onToggle} error={error}>
      {accounts === null && !error && <p className="px-4 text-secondary text-muted">Looking for Claude Code accounts</p>}
      {accounts?.length === 0 && <p className="px-4 text-secondary text-muted">No Claude Code account folder was found.</p>}
      {accounts && accounts.length > 0 && (
        <div className="mx-3 rounded-field border border-line-soft">
          {accounts.map((account) =>
            account.shared_with ? (
              <SettingsSection
                key={account.config_dir}
                label={account.name}
                summary={`Shared with ${account.shared_with}`}
                open={expanded.includes(account.config_dir)}
                onToggle={() => toggle(account.config_dir)}
              >
                {details(account)}
                <p className="px-4 pt-1 text-secondary text-muted">{sharedNote(account)}</p>
              </SettingsSection>
            ) : (
              <HooksSection
                key={account.config_dir}
                provider="claude"
                account={account.config_dir}
                label={account.name}
                open={expanded.includes(account.config_dir)}
                onToggle={() => toggle(account.config_dir)}
              >
                {details(account)}
              </HooksSection>
            ),
          )}
        </div>
      )}
      <SettingsRow label="Add folder" help="A Claude Code config folder outside ~/.claude and ~/.claude-profiles, the one CLAUDE_CONFIG_DIR points to.">
        {(field) => (
          <span className="flex min-w-0 items-center gap-1.5">
            <input
              id={field.id}
              aria-describedby={field.helpId}
              value={draft}
              placeholder="C:\path\to\config"
              spellCheck={false}
              disabled={busy}
              onChange={(event) => setDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Enter') add();
              }}
              className={`${FIELD} min-w-0 w-40 font-mono text-micro`}
            />
            <OutlineButton compact disabled={busy || folderDraft(draft) === null} onClick={add}>
              Add
            </OutlineButton>
          </span>
        )}
      </SettingsRow>
    </SettingsSection>
  );
}
