use crate::feed;
use crate::geometry::Rect;
use crate::model::{TrayState, tooltip, tray_state};
use crate::platform::{theme, tray_icon_size};
use crate::positions::{self, UiSettings, UiSettingsChange};
use crate::raster::render_tray;
use crate::shell::{self, Action};
use crate::usage_limits::{UsageLevel, tint};
use beacon_core::{Request, Snapshot};
use std::path::{Path, PathBuf};
use tauri::image::Image;
use tauri::menu::{
    CheckMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu,
};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

const SNOOZE: &str = "snooze";
const SNOOZE_MINUTES: [(u64, &str); 3] = [
    (5, "Snooze for 5 minutes"),
    (15, "Snooze for 15 minutes"),
    (60, "Snooze for 1 hour"),
];

type Item = Box<dyn IsMenuItem<Wry>>;

pub struct Tray {
    icon: TrayIcon,
    home: PathBuf,
    state: TrayState,
    tint: Option<UsageLevel>,
    tooltip: String,
    snoozed: bool,
    finished: usize,
}

fn image(state: TrayState, tint: Option<UsageLevel>) -> Image<'static> {
    let size = tray_icon_size();
    Image::new_owned(
        render_tray(state, tint, size, theme::taskbar()).straight_rgba(),
        size as u32,
        size as u32,
    )
}

fn plain(app: &AppHandle, id: &str, label: &str, enabled: bool) -> tauri::Result<Item> {
    Ok(Box::new(MenuItem::with_id(
        app,
        id,
        label,
        enabled,
        None::<&str>,
    )?))
}

fn checkable(
    app: &AppHandle,
    id: &str,
    label: &str,
    enabled: bool,
    checked: bool,
) -> tauri::Result<Item> {
    Ok(Box::new(CheckMenuItem::with_id(
        app,
        id,
        label,
        enabled,
        checked,
        None::<&str>,
    )?))
}

fn separator(app: &AppHandle) -> tauri::Result<Item> {
    Ok(Box::new(PredefinedMenuItem::separator(app)?))
}

fn submenu(app: &AppHandle, title: &str, items: Vec<Item>) -> tauri::Result<Item> {
    let items: Vec<&dyn IsMenuItem<Wry>> = items.iter().map(|item| item.as_ref()).collect();
    Ok(Box::new(Submenu::with_items(app, title, true, &items)?))
}

fn menu(app: &AppHandle, home: &Path, snoozed: bool, finished: usize) -> tauri::Result<Menu<Wry>> {
    let settings = positions::ui_settings(home);
    let mut snooze = SNOOZE_MINUTES
        .iter()
        .map(|(minutes, label)| plain(app, &format!("{SNOOZE}:{minutes}"), label, true))
        .collect::<tauri::Result<Vec<_>>>()?;
    snooze.push(separator(app)?);
    snooze.push(plain(app, "end-snooze", "End snooze", snoozed)?);
    let attention = vec![
        checkable(
            app,
            "notifications",
            "Notifications",
            true,
            settings.toasts_enabled,
        )?,
        checkable(
            app,
            "also-finished",
            "Notify when finished",
            true,
            settings.toast_on_finished,
        )?,
        checkable(app, "sounds", "Sounds", true, settings.sounds_enabled)?,
    ];
    let items = [
        plain(app, "open", "Open Beacon", true)?,
        plain(
            app,
            "acknowledge-finished",
            &format!("Acknowledge finished ({finished})"),
            finished > 0,
        )?,
        separator(app)?,
        submenu(app, "Snooze", snooze)?,
        separator(app)?,
        submenu(app, "Attention", attention)?,
        separator(app)?,
        plain(app, "settings", "Settings…", true)?,
        plain(app, "quit", "Quit Beacon", true)?,
    ];
    let items: Vec<&dyn IsMenuItem<Wry>> = items.iter().map(|item| item.as_ref()).collect();
    Menu::with_items(app, &items)
}

pub fn build(app: &AppHandle, home: PathBuf) -> tauri::Result<Tray> {
    let menu = menu(app, &home, false, 0)?;
    let menu_home = home.clone();
    let icon = TrayIconBuilder::with_id("beacon")
        .icon(image(TrayState::Quiet, None))
        .tooltip(tooltip(None))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| handle_menu(app, &menu_home, event))
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                shell::post(icon.app_handle(), Action::TogglePanel);
            }
        })
        .build(app)?;
    Ok(Tray {
        icon,
        home,
        state: TrayState::Quiet,
        tint: None,
        tooltip: tooltip(None),
        snoozed: false,
        finished: 0,
    })
}

pub fn menu_settings_changed(before: &UiSettings, after: &UiSettings) -> bool {
    let shown = |settings: &UiSettings| {
        (
            settings.toasts_enabled,
            settings.toast_on_finished,
            settings.sounds_enabled,
        )
    };
    shown(before) != shown(after)
}

fn flipped(home: &Path, id: &str) -> Option<UiSettingsChange> {
    let current = positions::ui_settings(home);
    let change = UiSettingsChange::default();
    Some(match id {
        "notifications" => UiSettingsChange {
            toasts_enabled: Some(!current.toasts_enabled),
            ..change
        },
        "also-finished" => UiSettingsChange {
            toast_on_finished: Some(!current.toast_on_finished),
            ..change
        },
        "sounds" => UiSettingsChange {
            sounds_enabled: Some(!current.sounds_enabled),
            ..change
        },
        _ => return None,
    })
}

fn handle_menu(app: &AppHandle, home: &Path, event: MenuEvent) {
    let id = event.id().as_ref();
    match id {
        "open" => shell::post(app, Action::OpenPanel),
        "acknowledge-finished" => feed::send(home.to_path_buf(), Request::AcknowledgeFinished),
        "settings" => shell::post(app, Action::OpenSettings),
        "end-snooze" => feed::send(home.to_path_buf(), Request::Unsnooze { session_id: None }),
        "quit" => shell::post(app, Action::Quit),
        _ => {
            if let Some(change) = flipped(home, id) {
                return shell::post(app, Action::ChangeSettings(change));
            }
            if let Some(minutes) = id
                .strip_prefix(SNOOZE)
                .and_then(|minutes| minutes.strip_prefix(':')?.parse().ok())
            {
                feed::send(
                    home.to_path_buf(),
                    Request::Snooze {
                        session_id: None,
                        minutes,
                    },
                );
            }
        }
    }
}

impl Tray {
    pub fn show(&mut self, snapshot: Option<&Snapshot>) {
        let state = tray_state(snapshot);
        let usage_tint = tint(snapshot.and_then(|snapshot| snapshot.account_usage.as_ref()));
        let redraw = std::mem::discriminant(&state) != std::mem::discriminant(&self.state)
            || usage_tint != self.tint;
        (self.state, self.tint) = (state, usage_tint);
        if redraw {
            self.retheme();
        }
        let tooltip = tooltip(snapshot);
        if tooltip != self.tooltip {
            if let Err(error) = self.icon.set_tooltip(Some(&tooltip)) {
                log_error!("cannot update the tray tooltip: {error}");
            }
            self.tooltip = tooltip;
        }
        let snoozed = snapshot.is_some_and(|snapshot| snapshot.snoozed_until_ms.is_some());
        let finished = snapshot.map_or(0, |snapshot| {
            snapshot
                .sessions
                .iter()
                .filter(|session| session.is_visible_finished())
                .count()
        });
        if snoozed != self.snoozed || finished != self.finished {
            self.snoozed = snoozed;
            self.finished = finished;
            self.refresh_menu();
        }
    }

    pub fn retheme(&self) {
        if let Err(error) = self.icon.set_icon(Some(image(self.state, self.tint))) {
            log_error!("cannot update the tray icon: {error}");
        }
    }

    pub fn refresh_menu(&self) {
        let rebuilt = menu(
            self.icon.app_handle(),
            &self.home,
            self.snoozed,
            self.finished,
        );
        if let Err(error) = rebuilt.and_then(|menu| self.icon.set_menu(Some(menu))) {
            log_error!("cannot rebuild the tray menu: {error}");
        }
    }

    pub fn rect(&self) -> Option<Rect> {
        let rect = self.icon.rect().ok().flatten()?;
        let (position, size) = (
            rect.position.to_physical::<i32>(1.0),
            rect.size.to_physical::<i32>(1.0),
        );
        Some(Rect::sized(position.x, position.y, size.width, size.height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("beacon-tray-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        home
    }

    #[test]
    fn a_checkable_item_flips_the_current_value_of_its_setting() {
        let home = home("flip");
        let change = flipped(&home, "notifications").unwrap();
        assert_eq!(change.toasts_enabled, Some(false));
        positions::save_ui_settings(&home, change).unwrap();
        assert_eq!(
            flipped(&home, "notifications").unwrap().toasts_enabled,
            Some(true)
        );
        assert_eq!(
            flipped(&home, "also-finished").unwrap().toast_on_finished,
            Some(false)
        );
        assert_eq!(flipped(&home, "sounds").unwrap().sounds_enabled, Some(true));
        assert!(flipped(&home, "quit").is_none());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn only_the_settings_the_menu_shows_rebuild_it() {
        let before = UiSettings::default();
        let changed = |edit: fn(&mut UiSettings)| {
            let mut after = before.clone();
            edit(&mut after);
            menu_settings_changed(&before, &after)
        };
        assert!(changed(
            |settings| settings.sounds_enabled = !settings.sounds_enabled
        ));
        assert!(!changed(|settings| settings.idle_opacity = 0.2));
        assert!(!changed(
            |settings| settings.hotkey = "Ctrl+Alt+K".to_string()
        ));
        assert!(!changed(|settings| settings.quit_when_idle_minutes = 99));
    }
}
