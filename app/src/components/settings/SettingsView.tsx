import { useEffect, useState } from 'react';
import { flushSync } from 'react-dom';
import {
  appInfo,
  cachedAppInfo,
  cachedOverlay,
  findUpdate,
  getCards,
  getOverlay,
  onSettingsChanged,
  openLogsFolder,
  openUpdate,
  previewAttention,
  quitApp,
  setCards,
  setConfig,
  setDisplay,
  setDisplayAvoided,
  setHotkeyPaused,
  setOverlayPosition,
  setStyle,
  type AppInfo,
  type Cards,
  type LiveConfig,
  type Overlay,
  type BuiltInProvider,
  type UiSettings,
} from '../../beacon';
import { errorText } from '../../lib/format.ts';
import { PROVIDER_LABELS } from '../../lib/sessions.ts';
import {
  ATTENTION_CHOICES,
  attentionSummary,
  avoidedLabel,
  behaviourSummary,
  CARD_CHOICES,
  CARD_RANGE,
  CLEAR_CHOICES,
  displayLabel,
  labelOf,
  OPACITY_RANGE,
  PILL_BACKGROUND_CHOICES,
  overlaySummary,
  PEEK_RANGE,
  percent,
  positionChoices,
  QUIT_CHOICES,
  REPEAT_CHOICES,
  SIZE_CHOICES,
  stallMinutes,
  START_CHOICES,
  startupSummary,
  STYLE_CHOICES,
  VISIBILITY_CHOICES,
} from '../../lib/settings.ts';
import { AwaySection } from './AwaySection';
import { AccountsSection } from './AccountsSection';
import { HooksSection } from './HooksSection';
import { OutlineButton } from '../ui/OutlineButton';
import { SegmentedControl } from '../ui/SegmentedControl';
import { Select } from './Select';
import { FIELD, SettingsRow } from './SettingsRow';
import { SettingsSection } from './SettingsSection';
import { ShortcutRecorder } from './ShortcutRecorder';
import { Slider } from './Slider';
import { Switch } from './Switch';
import { TextButton } from '../ui/TextButton';

export type SettingsPart = 'overlay' | 'attention' | 'away' | 'startup' | 'behaviour' | 'hooks' | 'accounts' | 'about' | BuiltInProvider;

interface SettingsViewProps {
  config: LiveConfig | null;
  ui: UiSettings;
  openParts: SettingsPart[];
  onToggle: (part: SettingsPart) => void;
  onChangeUi: (change: Partial<UiSettings>) => Promise<UiSettings>;
}

export function SettingsView({ config, ui, openParts, onToggle, onChangeUi }: SettingsViewProps) {
  const [info, setInfo] = useState<AppInfo | null>(cachedAppInfo);
  const [overlay, setOverlay] = useState<Overlay | null>(cachedOverlay);
  const [cards, setCardsShown] = useState<Cards | null>(null);
  const [stallText, setStallText] = useState<string | null>(null);
  const [update, setUpdate] = useState<string | null>();
  const [checking, setChecking] = useState(false);
  const [errors, setErrors] = useState<Partial<Record<SettingsPart, string | null>>>({});

  const attempt = <T,>(part: SettingsPart, work: Promise<T>, done?: (value: T) => void) =>
    work.then(
      (value) => {
        setErrors((current) => ({ ...current, [part]: null }));
        done?.(value);
      },
      (error) => setErrors((current) => ({ ...current, [part]: errorText(error) })),
    );

  const change = (part: SettingsPart, update: Partial<UiSettings>) => attempt(part, onChangeUi(update));
  const changeOverlay = (work: Promise<void>) => attempt('overlay', work.then(getOverlay), setOverlay);
  const changeCards = (update: Partial<Cards>) => attempt('attention', setCards(update), setCardsShown);
  const section = (part: SettingsPart) => ({ open: openParts.includes(part), onToggle: () => onToggle(part), error: errors[part] });

  useEffect(() => {
    const reload = () => {
      attempt('overlay', getOverlay(), setOverlay);
      attempt('attention', getCards(), setCardsShown);
    };
    attempt('about', appInfo(), setInfo);
    reload();
    const subscription = onSettingsChanged(reload);
    return () => void subscription.then((unlisten) => unlisten());
  }, []);

  const commitStall = () => {
    if (stallText === null) return;
    const minutes = stallMinutes(stallText);
    if (minutes === null) {
      setErrors((current) => ({ ...current, behaviour: 'Enter a whole number of minutes from 1 to 240' }));
      return;
    }
    attempt('behaviour', setConfig({ stall_minutes: minutes }), () => setStallText(null));
  };

  const checkForUpdate = () => {
    setChecking(true);
    void attempt('about', findUpdate(), setUpdate).finally(() => setChecking(false));
  };

  const target = overlay?.displays.find((display) => display.target);

  return (
    <div>
      <SettingsSection label="Overlay" summary={overlaySummary(ui, overlay)} {...section('overlay')}>
        <SettingsRow label="Style" help="The edge tab is a thin strip on a screen edge; the pill floats near a corner." disabled={!overlay}>
          {(field) => (
            <SegmentedControl
              field={field}
              choices={STYLE_CHOICES}
              value={overlay?.style ?? 'tab'}
              disabled={!overlay}
              onChange={(style) => changeOverlay(setStyle(style))}
            />
          )}
        </SettingsRow>
        {overlay?.style === 'pill' && (
          <SettingsRow label="Pill background" help="None shows only the status icons floating on the desktop.">
            {(field) => (
              <SegmentedControl
                field={field}
                choices={PILL_BACKGROUND_CHOICES}
                value={ui.pill_background}
                onChange={(pill_background) => change('overlay', { pill_background })}
              />
            )}
          </SettingsRow>
        )}
        <SettingsRow label="Show overlay" help="When the overlay appears on screen.">
          {(field) => (
            <Select
              field={field}
              choices={VISIBILITY_CHOICES}
              text={labelOf(VISIBILITY_CHOICES, ui.visibility)}
              selected={(visibility) => visibility === ui.visibility}
              onChoose={(visibility) => change('overlay', { visibility })}
            />
          )}
        </SettingsRow>
        <SettingsRow
          label="Reveal on hover"
          help="Move the pointer to the overlay's edge or corner to show it while hidden."
          disabled={ui.visibility === 'never'}
        >
          {(field) => (
            <Switch
              field={field}
              checked={ui.reveal_on_hover}
              disabled={ui.visibility === 'never'}
              onChange={(reveal_on_hover) => change('overlay', { reveal_on_hover })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Open panel on hover" help="Hover over the overlay to open the panel; when off, click the edge tab or the pill's arrow.">
          {(field) => (
            <Switch field={field} checked={ui.open_on_hover} onChange={(open_on_hover) => change('overlay', { open_on_hover })} />
          )}
        </SettingsRow>
        <SettingsRow label="Size" help="Size of the edge tab or the pill.">
          {(field) => (
            <SegmentedControl
              field={field}
              choices={SIZE_CHOICES}
              value={ui.size}
              onChange={(size) => change('overlay', { size })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Idle opacity" help="Opacity of the overlay when no session needs attention.">
          {(field) => (
            <Slider
              field={field}
              value={ui.idle_opacity}
              range={OPACITY_RANGE}
              format={percent}
              onCommit={(idle_opacity) => change('overlay', { idle_opacity })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Display" help="The display the overlay and the panel appear on." disabled={!overlay}>
          {(field) => (
            <Select
              field={field}
              choices={(overlay?.displays ?? []).map((display) => ({ value: display.id, label: displayLabel(display) }))}
              text={target ? displayLabel(target) : 'None'}
              selected={(id) => id === target?.id}
              disabled={!overlay}
              onChoose={(id) => changeOverlay(setDisplay(id))}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Never show on" help="Displays Beacon will not use, even if the chosen display is disconnected." disabled={!overlay}>
          {(field) => (
            <Select
              field={field}
              multiple
              choices={(overlay?.displays ?? []).map((display) => ({ value: display.id, label: displayLabel(display) }))}
              text={avoidedLabel(overlay?.displays ?? [])}
              selected={(id) => overlay?.displays.some((display) => display.id === id && display.avoided) ?? false}
              disabled={!overlay}
              onChoose={(id) =>
                changeOverlay(setDisplayAvoided(id, !overlay?.displays.some((display) => display.id === id && display.avoided)))
              }
            />
          )}
        </SettingsRow>
        <SettingsRow label="Position" help="Where the overlay sits on its display." disabled={!overlay?.position}>
          {(field) => (
            <Select
              field={field}
              choices={positionChoices(overlay?.style ?? 'tab')}
              text={overlay?.position ? labelOf(positionChoices(overlay.style), overlay.position) : 'None'}
              selected={(position) => position === overlay?.position}
              disabled={!overlay?.position}
              onChoose={(position) => changeOverlay(setOverlayPosition(position))}
            />
          )}
        </SettingsRow>
        <SettingsRow
          label="Pin panel during activity"
          help="Keeps the panel open without taking focus while a session is active, and closes 5 seconds after it stops."
        >
          {(field) => (
            <Switch
              field={field}
              checked={ui.pin_while_active}
              onChange={(pin_while_active) => change('overlay', { pin_while_active })}
            />
          )}
        </SettingsRow>
      </SettingsSection>
      <SettingsSection label="Attention" summary={attentionSummary(ui)} {...section('attention')}>
        <SettingsRow label="Style" help="How the overlay shows that a session needs you.">
          {(field) => (
            <SegmentedControl
              field={field}
              choices={ATTENTION_CHOICES}
              value={ui.attention_style}
              onChange={(attention_style) => change('attention', { attention_style })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Repeat pulse" help="How often the overlay pulses until you open the panel.">
          {(field) => (
            <Select
              field={field}
              choices={REPEAT_CHOICES}
              text={labelOf(REPEAT_CHOICES, ui.attention_repeat_seconds)}
              selected={(seconds) => seconds === ui.attention_repeat_seconds}
              onChoose={(attention_repeat_seconds) => change('attention', { attention_repeat_seconds })}
            />
          )}
        </SettingsRow>
        <SettingsRow
          label="Label duration"
          help="How long the session name stays visible on the overlay."
          disabled={ui.attention_style !== 'pulse_peek'}
        >
          {(field) => (
            <Slider
              field={field}
              value={ui.peek_seconds}
              range={PEEK_RANGE}
              format={(seconds) => `${seconds} s`}
              disabled={ui.attention_style !== 'pulse_peek'}
              onCommit={(peek_seconds) => change('attention', { peek_seconds })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Notifications" help="Show an on-screen notification when a session needs you. Permission requests stay until answered.">
          {(field) => (
            <Switch
              field={field}
              checked={ui.toasts_enabled}
              onChange={(toasts_enabled) => change('attention', { toasts_enabled })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Notify when finished" help="Show a notification when a session finishes." disabled={!ui.toasts_enabled}>
          {(field) => (
            <Switch
              field={field}
              checked={ui.toast_on_finished}
              disabled={!ui.toasts_enabled}
              onChange={(toast_on_finished) => change('attention', { toast_on_finished })}
            />
          )}
        </SettingsRow>
        <SettingsRow
          label="Notification position"
          help="Shared with Lattice, Duet and Slate. You can also drag any notification to move it."
          disabled={!cards}
        >
          {(field) => (
            <Select
              field={field}
              choices={CARD_CHOICES}
              text={cards ? labelOf(CARD_CHOICES, cards.place) : 'None'}
              selected={(place) => place === cards?.place}
              disabled={!cards}
              onChoose={(place) => changeCards({ place })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Minimum duration" help="Shortest time a notification stays on screen. Longer messages stay longer." disabled={!cards}>
          {(field) => (
            <Slider
              field={field}
              value={cards?.seconds ?? CARD_RANGE.min}
              range={CARD_RANGE}
              format={(seconds) => `${seconds} s`}
              disabled={!cards}
              onCommit={(seconds) => changeCards({ seconds })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Over full-screen apps" help="Show notifications over full-screen games and videos." disabled={!cards}>
          {(field) => (
            <Switch field={field} checked={cards?.games ?? false} disabled={!cards} onChange={(games) => changeCards({ games })} />
          )}
        </SettingsRow>
        <SettingsRow label="Sounds" help="Play a sound when a session needs you or finishes.">
          {(field) => (
            <Switch
              field={field}
              checked={ui.sounds_enabled}
              onChange={(sounds_enabled) => change('attention', { sounds_enabled })}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Preview" help="Shows the attention style on the overlay once.">
          {(field) => (
            <OutlineButton
              compact
              id={field.id}
              aria-describedby={field.helpId}
              onClick={() => attempt('attention', previewAttention())}
            >
              Show
            </OutlineButton>
          )}
        </SettingsRow>
      </SettingsSection>
      <AwaySection open={openParts.includes('away')} onToggle={() => onToggle('away')} />
      <SettingsSection label="Startup" summary={startupSummary(ui)} {...section('startup')}>
        <SettingsRow label="Start Beacon" help="When Beacon starts automatically.">
          {(field) => (
            <Select
              field={field}
              choices={START_CHOICES}
              text={labelOf(START_CHOICES, ui.start_mode)}
              selected={(mode) => mode === ui.start_mode}
              onChoose={(start_mode) => change('startup', { start_mode })}
            />
          )}
        </SettingsRow>
        <SettingsRow
          label="Auto-close after"
          help="When started by a session, Beacon closes after this time with no open sessions."
          disabled={ui.start_mode !== 'claude'}
        >
          {(field) => (
            <Select
              field={field}
              choices={QUIT_CHOICES}
              text={labelOf(QUIT_CHOICES, ui.quit_when_idle_minutes)}
              selected={(minutes) => minutes === ui.quit_when_idle_minutes}
              disabled={ui.start_mode !== 'claude'}
              onChoose={(quit_when_idle_minutes) => change('startup', { quit_when_idle_minutes })}
            />
          )}
        </SettingsRow>
      </SettingsSection>
      <SettingsSection label="Behaviour" summary={behaviourSummary(ui, config)} {...section('behaviour')}>
        <SettingsRow
          label="Answer headless runs"
          help="When off, permission requests from unattended claude -p runs pass through without waiting."
          disabled={!config}
        >
          {(field) => (
            <Switch
              field={field}
              checked={config?.answer_unattended ?? false}
              disabled={!config}
              onChange={(checked) => attempt('behaviour', setConfig({ answer_unattended: checked }))}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Stalled after" help="Mark a working session as stalled after this many minutes with no activity. Press Enter to apply." disabled={!config}>
          {(field) => (
            <span className="flex shrink-0 items-center gap-1.5">
              <input
                id={field.id}
                aria-describedby={field.helpId}
                inputMode="numeric"
                disabled={!config}
                value={stallText ?? String(config?.stall_minutes ?? '')}
                onChange={(event) => setStallText(event.target.value)}
                onBlur={commitStall}
                onKeyDown={(event) => {
                  if (event.key === 'Enter') commitStall();
                  if (event.key === 'Escape') flushSync(() => setStallText(null));
                }}
                className={`${FIELD} w-12 text-right tabular-nums`}
              />
              <span className="text-secondary text-muted">min</span>
            </span>
          )}
        </SettingsRow>
        <SettingsRow label="Clear finished after" help="Automatically acknowledge finished sessions after this time." disabled={!config}>
          {(field) => (
            <Select
              field={field}
              choices={CLEAR_CHOICES}
              text={config ? labelOf(CLEAR_CHOICES, config.clear_finished_minutes) : ''}
              selected={(minutes) => minutes === config?.clear_finished_minutes}
              disabled={!config}
              onChoose={(clear_finished_minutes) => attempt('behaviour', setConfig({ clear_finished_minutes }))}
            />
          )}
        </SettingsRow>
        <SettingsRow label="Shortcut" help="Opens and closes the panel from anywhere. Click the field, then press the keys.">
          {(field) => (
            <ShortcutRecorder
              field={field}
              value={ui.hotkey}
              onRecord={(hotkey) => change('behaviour', { hotkey })}
              onPause={(paused) => attempt('behaviour', setHotkeyPaused(paused))}
            />
          )}
        </SettingsRow>
      </SettingsSection>
      <AccountsSection open={openParts.includes('accounts')} onToggle={() => onToggle('accounts')} />
      <SettingsSection label="Session integrations" summary="Claude Code, Codex, Antigravity, GitHub Copilot" {...section('hooks')}>
        <div className="mx-3 rounded-field border border-line-soft">
          {(Object.keys(PROVIDER_LABELS) as BuiltInProvider[]).map((provider) => (
            <HooksSection key={provider} provider={provider} {...section(provider)} />
          ))}
        </div>
        <p className="px-4 pt-3 text-secondary text-muted">
          For another local agent, send its lifecycle events with <code>beacon.exe track</code>. For the format, run <code>beacon.exe help</code> in <code>%LOCALAPPDATA%\Beacon\app</code>.
        </p>
      </SettingsSection>
      <SettingsSection label="About" summary={info ? `Beacon ${info.version}` : ''} {...section('about')}>
        <SettingsRow label="Version">
          {(field) => (
            <span id={field.id} className="font-mono text-secondary text-muted tabular-nums">
              {info?.version}
            </span>
          )}
        </SettingsRow>
        <SettingsRow label="Updates" help="Checks GitHub for the latest version. Only checks when you click this.">
          {(field) =>
            update ? (
              <OutlineButton id={field.id} aria-describedby={field.helpId} onClick={() => attempt('about', openUpdate())}>
                Download Beacon {update}
              </OutlineButton>
            ) : (
              <OutlineButton id={field.id} aria-describedby={field.helpId} disabled={checking} onClick={checkForUpdate}>
                {checking ? 'Checking…' : update === null ? 'Up to date' : 'Check for updates'}
              </OutlineButton>
            )
          }
        </SettingsRow>
        <SettingsRow label="Home" help={info?.home}>
          {(field) => (
            <span id={field.id} className="min-w-0 truncate font-mono text-micro text-muted">
              {info?.home}
            </span>
          )}
        </SettingsRow>
        <div className="flex h-11 items-center justify-between px-4">
          <TextButton onClick={() => attempt('about', openLogsFolder())}>Open logs folder</TextButton>
          <TextButton onClick={() => attempt('about', quitApp())}>Quit Beacon</TextButton>
        </div>
      </SettingsSection>
    </div>
  );
}
