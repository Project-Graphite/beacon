import type { AccountUsage, AccountView, Session } from '../beacon';
import { usageLabel } from './account.ts';

export const accountTag = (session: Session, accountCount: number): string | null =>
  accountCount > 1 && session.provider === 'claude' ? (session.account ?? null) : null;

export const freshestUsage = (cached: AccountUsage | null, probed: AccountUsage | null): AccountUsage | null =>
  probed && (!cached || (probed.fetched_ms ?? 0) >= (cached.fetched_ms ?? 0)) ? probed : cached;

export const accountUsageText = (usage: AccountUsage | null): string => (usage && usageLabel(usage)) || 'No usage yet';

export const accountsSummary = (accounts: AccountView[]): string =>
  accounts.length === 1 ? accounts[0].name : `${accounts.length} accounts`;

export const sharedNote = (account: AccountView): string | null =>
  account.shared_with && `Shares settings.json with ${account.shared_with}: one install covers both.`;

export const folderDraft = (text: string): string | null => text.trim().replace(/^"(.*)"$/, '$1') || null;
