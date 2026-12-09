use crate::alerts::{AlertEntry, AlertKind, AlertLog};
use crate::away::{self, AwayWatch};
use crate::displays::{DisplayChoice, target};
use crate::feed::{self, Feed};
use crate::geometry::{
    Corner, Edge, PressTarget, Rect, place_panel, place_panel_on_edge, press_target, primary,
};
use crate::jump;
use crate::model::{
    LINGER, Peek, PeekBatch, PillModel, Pin, Presence, TabTone, Unseen, Unused, alerting_count,
    claude_active, claude_engaged, in_use, overlay_wanted, peek_for, pin_decision, tab_tone,
};
use crate::panel::{self, PANEL};
use crate::platform::{
    self, pill,
    pill::{PillEvent, TabModel},
};
use crate::positions::{
    self, AttentionStyle, StartMode, Style, UiSettings, UiSettingsChange, Visibility,
};
use crate::sounds::sound_for;
use crate::toasts::{self, Alert, Toaster, verb};
use crate::tray::{self, Tray};
use crate::usage_limits::UsageWatch;
use crate::wakes::Wakes;
use beacon_core::{Notice, Request, Snapshot, now_ms};
use serde::Serialize;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, WebviewWindow};

const HOVER_CLOSE: Duration = Duration::from_millis(400);
const CLOSE_DELAY: Duration = Duration::from_millis(160);
const TOAST_BATCH: Duration = Duration::from_secs(2);
const PREVIEW_TAIL: Duration = Duration::from_secs(1);
const INITIAL_PANEL_HEIGHT: f64 = 120.0;
const KEPT_WARM: Duration = Duration::from_secs(45);
const KEPT_WARM_WHILE_ACTIVE: Duration = Duration::from_secs(60);
const PREVIEW_TEXT: &str = "A session needs you (preview)";

pub enum Action {
    Snapshot(Option<Snapshot>),
    Pill(PillEvent),
    TogglePanel,
    OpenPanel,
    ClosePanel,
    FinishClosing(u64),
    PanelHeight(f64),
    FlushToasts,
    Notice(Notice),
    AwayChanged,
    ClearAlerts,
    ToastFocus(Vec<String>),
    AcknowledgeFocus(Vec<String>),
    PeekGains(Vec<String>, Vec<String>),
    SetStyle(Style),
    ShowOn(String),
    ToggleAvoided(String),
    MoveToCorner(Corner),
    MoveToEdge(Edge),
    SettingsChanged,
    ChangeSettings(UiSettingsChange),
    OpenSettings,
    PreviewAttention,
    Recheck,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Hover,
    Sticky,
    Pinned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct Opened {
    mode: Mode,
    focused: bool,
    edge: Option<Edge>,
}

#[derive(Clone, Serialize)]
struct OpenedPayload<'a> {
    #[serde(flatten)]
    opened: Opened,
    snapshot: Option<&'a Snapshot>,
    ui: &'a UiSettings,
}

#[derive(Serialize)]
struct InitialData<'a> {
    snapshot: Option<&'a Snapshot>,
    ui: &'a UiSettings,
}

struct Panel {
    window: WebviewWindow,
    mode: Mode,
    focused: bool,
    ready: bool,
    announced: Option<Opened>,
    left_at: Option<Instant>,
    closing: Option<u64>,
    hidden_since: Option<Instant>,
}

pub struct Shell {
    app: AppHandle,
    feed: Arc<Feed>,
    tray: Tray,
    snapshot: Option<Snapshot>,
    toaster: Toaster,
    panel: Option<Panel>,
    panel_height: f64,
    unseen: Unseen,
    closings: u64,
    settings: UiSettings,
    display_choice: DisplayChoice,
    presence: Presence,
    unused: Unused,
    quit_armed: Option<Instant>,
    peek_batch: PeekBatch,
    preview: Option<Instant>,
    was_active: bool,
    pin_dismissed: bool,
    pin_released: Option<Instant>,
    revealed: Option<Instant>,
    settings_requested: bool,
    wakes: Wakes,
    away: AwayWatch,
    alert_log: AlertLog,
    usage_watch: UsageWatch,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
    static QUEUE: RefCell<VecDeque<Action>> = const { RefCell::new(VecDeque::new()) };
}

pub fn install(shell: Shell) {
    SHELL.with(|cell| cell.replace(Some(shell)));
}

pub fn dispatch(action: Action) {
    QUEUE.with(|queue| queue.borrow_mut().push_back(action));
    SHELL.with(|cell| {
        let Ok(mut shell) = cell.try_borrow_mut() else {
            return;
        };
        let Some(shell) = shell.as_mut() else {
            return;
        };
        while let Some(action) = QUEUE.with(|queue| queue.borrow_mut().pop_front()) {
            shell.handle(action);
        }
    });
}

pub fn post(app: &AppHandle, action: Action) {
    if let Err(error) = app.run_on_main_thread(move || dispatch(action)) {
        log_error!("cannot reach the main thread: {error}");
    }
}

impl Shell {
    pub fn new(app: AppHandle, feed: Arc<Feed>, tray: Tray) -> Shell {
        Shell {
            wakes: Wakes::start(app.clone()),
            app,
            tray,
            snapshot: None,
            toaster: Toaster::default(),
            panel: None,
            panel_height: INITIAL_PANEL_HEIGHT,
            unseen: Unseen::default(),
            closings: 0,
            settings: positions::ui_settings(&feed.home),
            display_choice: positions::display_choice(&feed.home),
            presence: Presence::default(),
            unused: Unused::default(),
            quit_armed: None,
            peek_batch: PeekBatch::default(),
            preview: None,
            was_active: false,
            pin_dismissed: false,
            pin_released: None,
            revealed: None,
            settings_requested: false,
            away: AwayWatch::new(&feed.home),
            alert_log: AlertLog::load(&feed.home),
            usage_watch: UsageWatch::default(),
            feed,
        }
    }

    fn handle(&mut self, action: Action) {
        match action {
            Action::Snapshot(snapshot) => self.take_snapshot(snapshot),
            Action::Pill(PillEvent::Entered) => self.prepare(),
            Action::Pill(PillEvent::Hovered | PillEvent::RevealHovered)
                if self.mode().is_none() && self.settings.open_on_hover =>
            {
                self.open(Mode::Hover, false)
            }
            Action::Pill(PillEvent::RevealHovered) if self.mode().is_none() => {
                self.revealed = Some(Instant::now());
                self.recheck_after(LINGER);
            }
            Action::Pill(PillEvent::Hovered | PillEvent::RevealHovered) => {}
            Action::Pill(PillEvent::Left) => {
                self.revealed = Some(Instant::now());
                self.recheck_after(LINGER);
            }
            Action::Pill(PillEvent::ThemeChanged) => self.tray.retheme(),
            Action::Pill(PillEvent::ChevronPressed) => match self.mode() {
                Some(Mode::Sticky | Mode::Pinned) => self.put_away(),
                _ => self.open(Mode::Sticky, false),
            },
            Action::Pill(PillEvent::Dragged) if self.mode().is_some() => self.place(),
            Action::Pill(PillEvent::Dragged) => {}
            Action::Pill(PillEvent::PeekPressed) => self.open(Mode::Sticky, true),
            Action::Pill(PillEvent::AcknowledgeFinished) => {
                feed::send(self.feed.home.clone(), Request::AcknowledgeFinished);
            }
            Action::Pill(PillEvent::Clicked) | Action::TogglePanel => match self.mode() {
                Some(Mode::Sticky | Mode::Pinned) => self.put_away(),
                _ => self.open(Mode::Sticky, true),
            },
            Action::Pill(PillEvent::Moved) => {
                self.display_choice = positions::display_choice(&self.feed.home);
                self.overlay_changed();
            }
            Action::Pill(PillEvent::HoverTick) => self.check_hover(),
            Action::Pill(PillEvent::FullscreenChanged) => self.yield_to_fullscreen(),
            Action::Pill(PillEvent::ForegroundChanged) => {
                if jump::has_done(self.snapshot.as_ref()) {
                    jump::resolve_focus(
                        &self.app,
                        self.snapshot.as_ref(),
                        Action::AcknowledgeFocus,
                    );
                }
                if self.mode() == Some(Mode::Sticky) {
                    self.close();
                }
                self.yield_to_fullscreen();
            }
            Action::Pill(PillEvent::Pressed(point)) => self.pressed(point),
            Action::OpenPanel => self.open(Mode::Sticky, true),
            Action::ClosePanel => self.put_away(),
            Action::FinishClosing(closing) => {
                if self
                    .panel
                    .as_ref()
                    .is_some_and(|panel| panel.closing == Some(closing))
                {
                    self.hide();
                }
            }
            Action::PanelHeight(height) => {
                self.panel_height = height;
                if let Some(panel) = &mut self.panel {
                    panel.ready = true;
                }
                self.place();
            }
            Action::FlushToasts => {
                jump::resolve_focus(&self.app, self.snapshot.as_ref(), Action::ToastFocus)
            }
            Action::ToastFocus(focused) => self.flush_toasts(&focused),
            Action::Notice(notice) => self.show_notice(&notice),
            Action::AcknowledgeFocus(focused) => {
                jump::acknowledge_focused(&self.feed.home, self.snapshot.as_ref(), &focused)
            }
            Action::PeekGains(gained, focused) => self.peek_gains(&gained, &focused),
            Action::SetStyle(style) => {
                if let Err(error) = positions::save_style(&self.feed.home, style) {
                    log_error!("cannot save the style: {error}");
                }
                pill::set_style(style);
                self.apply_settings();
                self.overlay_changed();
            }
            Action::ShowOn(display) => {
                self.change_displays(positions::choose_display(&self.feed.home, &display))
            }
            Action::ToggleAvoided(display) => {
                self.change_displays(positions::toggle_avoided(&self.feed.home, &display))
            }
            Action::MoveToCorner(corner) => {
                pill::move_to_corner(corner);
                self.overlay_changed();
            }
            Action::MoveToEdge(edge) => {
                pill::move_to_edge(edge);
                self.overlay_changed();
            }
            Action::SettingsChanged => {
                let before = self.settings.clone();
                self.apply_settings();
                if tray::menu_settings_changed(&before, &self.settings) {
                    self.tray.refresh_menu();
                }
            }
            Action::ChangeSettings(change) => {
                if let Err(error) = positions::save_ui_settings(&self.feed.home, change) {
                    log_error!("cannot save the settings: {error}");
                }
                self.apply_settings();
                self.overlay_changed();
            }
            Action::OpenSettings => {
                self.open(Mode::Sticky, true);
                self.settings_requested = self.mode().is_some();
            }
            Action::PreviewAttention => self.preview(),
            Action::AwayChanged => self.away.reload(&self.feed.home),
            Action::ClearAlerts => self.clear_alerts(),
            Action::Recheck => {}
            Action::Quit => return self.quit(),
        }
        self.follow_activity();
        self.announce();
        let mode = self.mode();
        pill::set_hover_polling(mode == Some(Mode::Hover));
        pill::set_panel_open(mode.is_some());
        pill::watch_presses(mode.is_some_and(|mode| mode != Mode::Pinned));
        self.settle();
        self.check_away();
    }

    fn put_away(&mut self) {
        self.pin_dismissed |= self.mode() == Some(Mode::Pinned);
        self.close();
    }

    fn yield_to_fullscreen(&mut self) {
        if self.mode() == Some(Mode::Pinned) && pill::fullscreen_in_front() {
            self.close();
        }
    }

    fn follow_activity(&mut self) {
        let active = claude_engaged(self.snapshot.as_ref());
        let (pin, dismissed) = pin_decision(
            self.was_active,
            active,
            self.settings.pin_while_active,
            self.pin_dismissed,
        );
        (self.was_active, self.pin_dismissed) = (active, dismissed);
        let pinned = self.mode() == Some(Mode::Pinned);
        match pin {
            Pin::Open => {
                self.pin_released = None;
                if !pinned && !pill::fullscreen_in_front() {
                    self.open(Mode::Pinned, false);
                }
            }
            Pin::Close if pinned && self.pin_released.is_none() => {
                self.pin_released = Some(Instant::now());
                self.recheck_after(LINGER);
            }
            Pin::Close | Pin::Keep | Pin::StayHidden => {}
        }
        if pinned
            && self
                .pin_released
                .is_some_and(|released| released.elapsed() >= LINGER)
        {
            self.pin_released = None;
            self.close();
        }
    }

    fn apply_settings(&mut self) {
        self.settings = positions::ui_settings(&self.feed.home);
        self.display_choice = positions::display_choice(&self.feed.home);
        pill::configure(self.settings.clone());
        self.show_tab();
    }

    fn overlay_changed(&self) {
        self.place();
        self.tray.refresh_menu();
        if self.panel.is_some()
            && let Err(error) = self
                .app
                .emit_to(PANEL, "beacon://settings-changed", &self.settings)
        {
            log_error!("cannot tell the panel the settings changed: {error}");
        }
    }

    fn quit(&mut self) {
        self.destroy();
        self.feed.shutdown();
        self.app.exit(0);
    }

    fn recheck_after(&self, delay: Duration) {
        self.wakes.after(delay);
    }

    fn preview_length(&self) -> Duration {
        Duration::from_secs_f64(self.settings.peek_seconds) + PREVIEW_TAIL
    }

    fn preview(&mut self) {
        if self.settings.visibility == Visibility::Never {
            return;
        }
        self.preview = Some(Instant::now());
        self.show_tab();
        if self.settings.attention_style == AttentionStyle::PulsePeek {
            pill::peek(Peek {
                text: PREVIEW_TEXT.to_string(),
                tone: TabTone::NeedsYou,
            });
        }
        self.recheck_after(self.preview_length());
    }

    fn settle(&mut self) {
        let now = Instant::now();
        if self
            .preview
            .is_some_and(|started| now.duration_since(started) >= self.preview_length())
        {
            self.preview = None;
            self.show_tab();
        }
        let never = self.settings.visibility == Visibility::Never;
        if never {
            self.presence = Presence::Hidden;
        }
        let needed = !never
            && (self.mode().is_some()
                || self.preview.is_some()
                || pill::hovered()
                || self
                    .revealed
                    .is_some_and(|revealed| now.duration_since(revealed) < LINGER)
                || overlay_wanted(self.snapshot.as_ref(), self.settings.visibility));
        let was_shown = self.presence == Presence::Shown;
        if let Some(linger) = self.presence.update(needed, now)
            && was_shown
        {
            self.recheck_after(linger);
        }
        let shown = self.presence.shown();
        pill::reveal(shown, !never && !shown && self.settings.reveal_on_hover);
        self.unused
            .observe(in_use(self.snapshot.as_ref(), self.mode().is_some()), now);
        let kept_warm = if claude_active(self.snapshot.as_ref()) {
            KEPT_WARM_WHILE_ACTIVE
        } else {
            KEPT_WARM
        };
        if self
            .panel
            .as_ref()
            .and_then(|panel| panel.hidden_since)
            .is_some_and(|since| since.elapsed() >= kept_warm)
        {
            self.destroy();
        }
        let minutes = if self.settings.start_mode == StartMode::Claude {
            self.settings.quit_when_idle_minutes
        } else {
            0
        };
        match self.unused.quit_in(minutes, now) {
            Some(wait) if wait.is_zero() => self.quit(),
            Some(wait) if self.quit_armed != Some(now + wait) => {
                self.quit_armed = Some(now + wait);
                self.recheck_after(wait);
            }
            Some(_) => {}
            None => self.quit_armed = None,
        }
    }

    fn peeking(&self, gained: &[String]) -> bool {
        !gained.is_empty()
            && self.mode().is_none()
            && self.settings.visibility != Visibility::Never
            && self.settings.attention_style == AttentionStyle::PulsePeek
    }

    fn peek_gains(&mut self, gained: &[String], focused: &[String]) {
        if !self.peeking(gained) {
            return;
        }
        let unfocused: Vec<String> = gained
            .iter()
            .filter(|id| !focused.contains(id))
            .cloned()
            .collect();
        let Some(snapshot) = self.snapshot.as_ref().filter(|_| !unfocused.is_empty()) else {
            return;
        };
        let batch = self.peek_batch.add(&unfocused, Instant::now());
        let sessions: Vec<_> = snapshot
            .sessions
            .iter()
            .filter(|session| session.alerting && batch.contains(&session.session_id))
            .collect();
        if let Some(peek) = peek_for(&sessions) {
            pill::peek(peek);
        }
    }

    fn mode(&self) -> Option<Mode> {
        self.panel
            .as_ref()
            .filter(|panel| panel.closing.is_none() && panel.hidden_since.is_none())
            .map(|panel| panel.mode)
    }

    fn change_displays(&mut self, saved: io::Result<()>) {
        if let Err(error) = saved {
            log_error!("cannot save the display choice: {error}");
        }
        self.display_choice = positions::display_choice(&self.feed.home);
        pill::retarget();
        self.overlay_changed();
    }

    fn placement(&self) -> Option<(Rect, f64)> {
        let monitors = platform::monitors();
        target(&monitors, &self.display_choice)
            .or(primary(&monitors))
            .map(|monitor| match pill::shown_tab() {
                Some((tab, edge)) => place_panel_on_edge(tab, edge, monitor, self.panel_height),
                None => place_panel(pill::shown_rect(), monitor, self.panel_height),
            })
    }

    fn prepare(&mut self) {
        if self.panel.is_some() {
            return;
        }
        let Some(placement) = self.placement() else {
            return;
        };
        let initial = serde_json::to_string(&InitialData {
            snapshot: self.snapshot.as_ref(),
            ui: &self.settings,
        });
        match initial
            .map_err(tauri::Error::from)
            .and_then(|initial| panel::create(&self.app, placement, &initial))
        {
            Ok(window) => {
                self.panel = Some(Panel {
                    window,
                    mode: Mode::Hover,
                    focused: false,
                    ready: false,
                    announced: None,
                    left_at: None,
                    closing: None,
                    hidden_since: Some(Instant::now()),
                });
                self.recheck_after(KEPT_WARM);
                self.recheck_after(KEPT_WARM_WHILE_ACTIVE);
            }
            Err(error) => log_error!("cannot create the panel: {error}"),
        }
    }

    fn open(&mut self, mode: Mode, focused: bool) {
        self.pin_dismissed &= mode == Mode::Pinned;
        pill::dismiss_peek();
        pill::reveal(self.settings.visibility != Visibility::Never, false);
        self.prepare();
        let Some(panel) = &mut self.panel else {
            return;
        };
        if panel.closing.is_some() || panel.hidden_since.is_some() {
            panel.closing = None;
            panel.mode = mode;
            panel.focused = false;
            panel.announced = None;
            panel.left_at = None;
        }
        if panel.hidden_since.take().is_some() {
            self.place();
            self.show();
            feed::send(self.feed.home.clone(), Request::Reconcile);
        }
        self.unseen.clear();
        self.show_tab();
        let Some(panel) = &mut self.panel else {
            return;
        };
        panel.mode = panel.mode.max(mode);
        if focused {
            panel.focused = true;
            match panel.window.hwnd() {
                Ok(hwnd) => platform::focus_window(hwnd.0),
                Err(error) => log_error!("cannot focus the panel: {error}"),
            }
        }
        self.place();
    }

    fn show(&self) {
        let Some(panel) = &self.panel else {
            return;
        };
        match panel.window.hwnd() {
            Ok(hwnd) => platform::show_without_activation(hwnd.0),
            Err(error) => log_error!("cannot show the panel: {error}"),
        }
        if let Err(error) = panel.window.as_ref().show() {
            log_error!("cannot show the panel page: {error}");
        }
    }

    fn hide(&mut self) {
        self.settings_requested = false;
        let Some(panel) = &mut self.panel else {
            return;
        };
        panel.closing = None;
        panel.hidden_since = Some(Instant::now());
        if let Err(error) = panel.window.as_ref().hide() {
            log_error!("cannot hide the panel page: {error}");
        }
        match panel.window.hwnd() {
            Ok(hwnd) => platform::hide_window(hwnd.0),
            Err(error) => log_error!("cannot hide the panel: {error}"),
        }
        self.recheck_after(KEPT_WARM);
        self.recheck_after(KEPT_WARM_WHILE_ACTIVE);
    }

    fn close(&mut self) {
        let Some(panel) = self
            .panel
            .as_mut()
            .filter(|panel| panel.closing.is_none() && panel.hidden_since.is_none())
        else {
            return;
        };
        self.closings += 1;
        panel.closing = Some(self.closings);
        if let Err(error) = self.app.emit_to(PANEL, "beacon://closing", ()) {
            log_error!("cannot tell the panel it is closing: {error}");
        }
        let (app, closing) = (self.app.clone(), self.closings);
        thread::spawn(move || {
            thread::sleep(CLOSE_DELAY);
            post(&app, Action::FinishClosing(closing));
        });
    }

    fn destroy(&mut self) {
        self.settings_requested = false;
        if let Some(panel) = self.panel.take()
            && let Err(error) = panel.window.destroy()
        {
            log_error!("cannot close the panel: {error}");
        }
    }

    fn place(&self) {
        let Some(panel) = &self.panel else {
            return;
        };
        let Some((rect, _)) = self.placement() else {
            return;
        };
        let placed = panel
            .window
            .hwnd()
            .map_err(|error| error.to_string())
            .and_then(|hwnd| {
                platform::place_window(hwnd.0, rect).map_err(|error| error.to_string())
            });
        if let Err(error) = placed {
            log_error!("cannot place the panel: {error}");
        }
    }

    fn announce(&mut self) {
        let Some(panel) = self
            .panel
            .as_mut()
            .filter(|panel| panel.ready && panel.closing.is_none() && panel.hidden_since.is_none())
        else {
            return;
        };
        let opened = Opened {
            mode: panel.mode,
            focused: panel.focused,
            edge: pill::anchor_edge(),
        };
        if panel.announced != Some(opened) {
            panel.announced = Some(opened);
            let payload = OpenedPayload {
                opened,
                snapshot: self.snapshot.as_ref(),
                ui: &self.settings,
            };
            if let Err(error) = self.app.emit_to(PANEL, "beacon://opened", payload) {
                log_error!("cannot tell the panel it opened: {error}");
            }
        }
        if std::mem::take(&mut self.settings_requested)
            && let Err(error) = self.app.emit_to(PANEL, "beacon://open-settings", ())
        {
            log_error!("cannot tell the panel to show its settings: {error}");
        }
    }

    fn panel_rect(&self) -> Option<Rect> {
        let window = &self.panel.as_ref()?.window;
        let (position, size) = (window.outer_position().ok()?, window.outer_size().ok()?);
        Some(Rect::sized(
            position.x,
            position.y,
            size.width as i32,
            size.height as i32,
        ))
    }

    fn pressed(&mut self, point: (i32, i32)) {
        if self.mode().is_none() {
            return;
        }
        match press_target(
            point,
            self.panel_rect(),
            &[pill::shown_rect(), self.tray.rect()],
        ) {
            PressTarget::Panel => self.open(Mode::Sticky, false),
            PressTarget::Outside
                if self.mode() != Some(Mode::Pinned) && !platform::menu_at(point) =>
            {
                self.close()
            }
            PressTarget::Anchor | PressTarget::Outside => {}
        }
    }

    fn check_hover(&mut self) {
        if self.mode() != Some(Mode::Hover) {
            return;
        }
        let cursor = platform::cursor_position();
        let inside = [pill::shown_rect(), self.panel_rect(), pill::reveal_rect()]
            .into_iter()
            .flatten()
            .any(|rect| rect.contains(cursor));
        let Some(panel) = &mut self.panel else {
            return;
        };
        match (inside, panel.left_at) {
            (true, _) => panel.left_at = None,
            (false, None) => panel.left_at = Some(Instant::now()),
            (false, Some(left_at)) if left_at.elapsed() >= HOVER_CLOSE => self.close(),
            (false, Some(_)) => {}
        }
    }

    fn show_tab(&self) {
        pill::show_tab(match self.preview {
            Some(started) => TabModel {
                tone: TabTone::NeedsYou,
                attention_since: Some(started),
                alerting: true,
            },
            None => TabModel {
                tone: tab_tone(self.snapshot.as_ref()),
                attention_since: self.unseen.since().map(|(_, newest)| newest),
                alerting: alerting_count(self.snapshot.as_ref()) > 0,
            },
        });
    }

    fn take_snapshot(&mut self, snapshot: Option<Snapshot>) {
        pill::show_model(PillModel::from_snapshot(snapshot.as_ref()));
        self.tray.show(snapshot.as_ref());
        if let Some(current) = &snapshot
            && self.toaster.observe(current)
        {
            let app = self.app.clone();
            thread::spawn(move || {
                thread::sleep(TOAST_BATCH);
                post(&app, Action::FlushToasts);
            });
        }
        if let Some(current) = &snapshot {
            let entered = self.toaster.take_entered();
            self.record_alerts(&entered);
            self.away.entered(&entered);
            self.watch_usage(current);
        }
        if let Some(current) = &snapshot
            && let Some(sound) = sound_for(
                self.snapshot.as_ref(),
                current,
                self.settings.sounds_enabled,
            )
        {
            platform::play_system_sound(sound.system_alias());
        }
        self.snapshot = snapshot;
        let gained = self.unseen.observe(self.snapshot.as_ref(), Instant::now());
        if self.mode().is_some() {
            self.unseen.clear();
        }
        if self.peeking(&gained) {
            jump::resolve_focus(&self.app, self.snapshot.as_ref(), |focused| {
                Action::PeekGains(gained, focused)
            });
        }
        self.show_tab();
        if self.mode().is_some()
            && let Err(error) = self.app.emit_to(PANEL, "beacon://snapshot", &self.snapshot)
        {
            log_error!("cannot send the snapshot to the panel: {error}");
        }
    }

    fn flush_toasts(&mut self, focused: &[String]) {
        let preferences = positions::ui_settings(&self.feed.home);
        if !preferences.toast_on_finished {
            self.toaster.drop_finished();
        }
        let Some(toast) = self
            .toaster
            .flush_unless_focused(focused)
            .filter(|_| preferences.toasts_enabled)
        else {
            return;
        };
        let decision = toast.decision.filter(|id| {
            self.snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.pending.iter().any(|request| request.id == *id))
        });
        toasts::show(&self.app, &toast.title, &toast.body, decision);
    }

    fn show_notice(&self, notice: &Notice) {
        if positions::ui_settings(&self.feed.home).toasts_enabled {
            toasts::show(
                &self.app,
                notice.title.as_deref().unwrap_or("Beacon"),
                &notice.message,
                None,
            );
        }
    }

    fn publish_alerts(&self) {
        if self.panel.is_some()
            && let Err(error) =
                self.app
                    .emit_to(PANEL, "beacon://alerts", self.alert_log.newest_first())
        {
            log_error!("cannot send the alerts to the panel: {error}");
        }
    }

    fn record(&mut self, entries: Vec<AlertEntry>) {
        if let Err(error) = self.alert_log.record(entries) {
            log_error!("cannot save the alert history: {error}");
        }
        self.publish_alerts();
    }

    fn clear_alerts(&mut self) {
        if let Err(error) = self.alert_log.clear() {
            log_error!("cannot clear the alert history: {error}");
        }
        self.publish_alerts();
    }

    fn record_alerts(&mut self, entered: &[Alert]) {
        let t_ms = now_ms();
        let entries: Vec<AlertEntry> = entered
            .iter()
            .filter_map(|alert| {
                Some(AlertEntry {
                    t_ms,
                    kind: AlertKind::of(alert.state)?,
                    session_id: Some(alert.session_id.clone()),
                    session: alert.name.clone(),
                    what: verb(alert.state)?.to_string(),
                    detail: alert
                        .request
                        .clone()
                        .or_else(|| alert.activity.clone())
                        .unwrap_or_default(),
                })
            })
            .collect();
        if !entries.is_empty() {
            self.record(entries);
        }
    }

    fn watch_usage(&mut self, snapshot: &Snapshot) {
        let crossings = self.usage_watch.observe(snapshot.account_usage.as_ref());
        if crossings.is_empty() {
            return;
        }
        if self.settings.toasts_enabled {
            for crossing in &crossings {
                toasts::show(&self.app, &crossing.title(), crossing.body(), None);
            }
        }
        let t_ms = now_ms();
        self.record(
            crossings
                .iter()
                .map(|crossing| AlertEntry {
                    t_ms,
                    kind: AlertKind::Usage,
                    session_id: None,
                    session: "Claude usage".to_string(),
                    what: crossing.title(),
                    detail: crossing.body().to_string(),
                })
                .collect(),
        );
    }

    fn check_away(&mut self) {
        let poll = self.away.poll(self.snapshot.as_ref(), Instant::now());
        if let Some((settings, push)) = poll.send {
            away::send_in_background(settings, push);
        }
        if let Some(delay) = poll.again {
            self.recheck_after(delay);
        }
    }
}
