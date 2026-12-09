import type { AlertEntry, AlertKind } from '../beacon';
import { resetTime } from './format.ts';
import type { Tone } from './sessions.ts';

const TONES: Record<AlertKind, Tone> = {
  permission: 'wip',
  question: 'wip',
  plan: 'wip',
  input: 'wip',
  stalled: 'muted',
  error: 'danger',
  done: 'live',
  usage: 'danger',
};

export const alertTone = (kind: AlertKind): Tone => TONES[kind];

export const alertTime = (entry: AlertEntry, now: number) => resetTime(new Date(entry.t_ms).toISOString(), now);

export const alertTarget = (entry: AlertEntry, known: ReadonlySet<string>): string | null =>
  entry.session_id !== null && known.has(entry.session_id) ? entry.session_id : null;

export const alertKey = (entry: AlertEntry) => `${entry.t_ms}:${entry.session_id ?? entry.what}`;
