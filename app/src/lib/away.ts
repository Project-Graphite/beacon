import type { AwaySettings, AwayService } from '../beacon';
import { labelOf, type Choice } from './settings.ts';

export const AWAY_SERVICES: Choice<AwayService>[] = [
  { value: 'ntfy', label: 'ntfy' },
  { value: 'webhook', label: 'Webhook' },
];

export const AWAY_IDLE_CHOICES: Choice<number>[] = [1, 2, 5, 10, 15, 30].map((value) => ({
  value,
  label: value === 1 ? '1 minute' : `${value} minutes`,
}));

export const AWAY_URL_HELP: Record<AwayService, string> = {
  ntfy: 'The full topic URL, for example https://ntfy.sh/my-topic.',
  webhook: 'Beacon POSTs a JSON body with the title, message and sessions to this URL.',
};

export function awaySummary(away: AwaySettings | null): string {
  if (!away) return '';
  if (!away.enabled) return 'Off';
  return `${labelOf(AWAY_SERVICES, away.service)} · after ${labelOf(AWAY_IDLE_CHOICES, away.idle_minutes)} idle or locked`;
}
