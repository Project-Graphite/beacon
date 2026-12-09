import type { Session } from '../beacon';
import { providerLabel, sessionTitle } from './sessions.ts';

export interface TextPart {
  text: string;
  match: boolean;
}

export interface FieldMatch {
  label: string;
  text: string;
}

const terms = (query: string) => query.toLowerCase().split(/\s+/).filter(Boolean);

export const isFiltering = (query: string) => terms(query).length > 0;

const hiddenFields = (session: Session): { label: string; text: string | null }[] => [
  { label: 'project', text: session.project },
  { label: 'path', text: session.cwd },
  { label: 'branch', text: session.branch },
  { label: 'account', text: session.account ?? null },
];

const shownFields = (session: Session) => [sessionTitle(session), providerLabel(session)];

const containsAny = (text: string, wanted: string[]) => wanted.some((term) => text.toLowerCase().includes(term));

export function matchesQuery(session: Session, query: string): boolean {
  const wanted = terms(query);
  const haystack = [...shownFields(session), ...hiddenFields(session).map(({ text }) => text ?? '')].join('\n').toLowerCase();
  return wanted.every((term) => haystack.includes(term));
}

export const filterSessions = (sessions: Session[], query: string): Session[] =>
  isFiltering(query) ? sessions.filter((session) => matchesQuery(session, query)) : sessions;

export function matchDetail(session: Session, query: string): FieldMatch | null {
  const wanted = terms(query);
  if (wanted.length === 0 || shownFields(session).some((text) => containsAny(text, wanted))) return null;
  const field = hiddenFields(session).find(({ text }) => text !== null && containsAny(text, wanted));
  return field ? { label: field.label, text: field.text! } : null;
}

export function highlightParts(text: string, query: string): TextPart[] {
  const lower = text.toLowerCase();
  const ranges = terms(query)
    .flatMap((term) => {
      const found: [number, number][] = [];
      for (let at = lower.indexOf(term); at !== -1; at = lower.indexOf(term, at + term.length)) found.push([at, at + term.length]);
      return found;
    })
    .sort((a, b) => a[0] - b[0]);
  const merged: [number, number][] = [];
  for (const range of ranges) {
    const last = merged.at(-1);
    if (last && range[0] <= last[1]) last[1] = Math.max(last[1], range[1]);
    else merged.push([...range]);
  }
  const parts: TextPart[] = [];
  let cursor = 0;
  for (const [start, end] of merged) {
    if (start > cursor) parts.push({ text: text.slice(cursor, start), match: false });
    parts.push({ text: text.slice(start, end), match: true });
    cursor = end;
  }
  if (cursor < text.length) parts.push({ text: text.slice(cursor), match: false });
  return parts;
}
