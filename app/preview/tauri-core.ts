import { version } from '../package.json';
import type { Session } from '../src/beacon';
import { promptPath } from '../src/lib/prompts.ts';
import { detail, ended, history, hooks, overlay, snapshot, ui } from './fixture';
import { emit, listen } from './tauri-event';

const settings = { ...ui };
let away = { enabled: false, service: 'ntfy', url: '', has_token: false, idle_minutes: 5 };
let cards = { place: 'top-end', seconds: 4, games: true };
let alerts = [
  { t_ms: Date.now() - 4 * 60_000, kind: 'permission', session_id: snapshot.sessions[0].session_id, session: 'beacon', what: 'needs permission', detail: 'Bash: npm test' },
  { t_ms: Date.now() - 52 * 60_000, kind: 'usage', session_id: null, session: 'Claude usage', what: '5-hour usage at 82%', detail: 'Approaching the limit' },
  { t_ms: Date.now() - 3 * 3_600_000, kind: 'done', session_id: 'gone', session: 'docs', what: 'finished', detail: '' },
];

Object.assign(window, { __beaconPreview: { emit, listen, snapshot } });

function update(sessionId: string, change: (session: (typeof snapshot.sessions)[number]) => Partial<(typeof snapshot.sessions)[number]>) {
  snapshot.sessions = snapshot.sessions.map((session) => (session.session_id === sessionId ? { ...session, ...change(session) } : session));
  emit('beacon://snapshot', snapshot);
}

const answers: Record<string, (args: Record<string, unknown>) => unknown> = {
  get_detail: ({ sessionId }) => detail(String(sessionId)),
  get_ended: () => ended,
  get_history: () => history,
  show_transcript: () => undefined,
  hooks_status: () => hooks,
  hooks_plan: () => 'No change to the settings file.',
  hooks_apply: () => hooks,
  accounts_status: () => [
    {
      name: 'Default',
      config_dir: 'C:\\Users\\you\\.claude',
      custom: false,
      settings_path: 'C:\\Users\\you\\.claude\\settings.json',
      shared_with: null,
      usage: null,
    },
  ],
  app_info: () => ({ version, home: 'C:\\Users\\you\\AppData\\Local\\Beacon' }),
  find_update: () => null,
  get_overlay: () => overlay,
  get_cards: () => cards,
  set_cards: ({ change }) => (cards = { ...cards, ...(change as Partial<typeof cards>) }),
  get_alerts: () => alerts,
  clear_alerts: () => {
    alerts = [];
    emit('beacon://alerts', alerts);
  },
  get_away: () => away,
  set_away: ({ change }) => {
    const { token, ...rest } = change as { token?: string };
    return (away = { ...away, ...rest, has_token: token === undefined ? away.has_token : token !== '' });
  },
  test_away: () => new Promise((done) => window.setTimeout(done, 600)),
  set_ui_settings: ({ change }) => Object.assign(settings, change),
  set_panel_height: ({ height }) => (window.frameElement as HTMLElement | null)?.style.setProperty('height', `${height}px`),
  dismiss: ({ sessionId }) => update(String(sessionId), () => ({ dismissed: true })),
  undismiss: ({ sessionId }) => update(String(sessionId), () => ({ dismissed: false })),
  decide: ({ id }) => {
    const request = snapshot.pending.find((pending) => pending.id === id);
    window.setTimeout(() => {
      snapshot.pending = snapshot.pending.filter((pending) => pending !== request);
      update(String(request?.session_id), () => ({ state: 'working', alerting: false, attention: false }));
    }, 400);
  },
  queue_prompt: ({ sessionId, text }) =>
    update(String(sessionId), (session) => ({
      prompts: [
        ...session.prompts,
        {
          id: Date.now(),
          preview: String(text),
          created_ms: Date.now(),
          status: promptPath(session as Session)?.path === 'wake' ? 'delivered' : 'queued',
          reason: null,
        },
      ],
    })),
  jump: () => ({ result: 'focused', kind: { type: 'editor', scheme: 'vscode' }, ambiguous: false, link_opened: true }),
  send_prompt_to_window: () => ({
    path: 'wake',
    outcome: { result: 'focused', kind: null, ambiguous: false, link_opened: false },
  }),
};

export async function invoke(command: string, args: Record<string, unknown> = {}) {
  return answers[command]?.(args);
}
