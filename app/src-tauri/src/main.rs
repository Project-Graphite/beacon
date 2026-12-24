#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[macro_use]
mod applog;
mod alerts;
mod away;
mod displays;
mod feed;
mod geometry;
mod jump;
mod model;
mod motion;
mod panel;
mod platform;
mod positions;
mod raster;
mod settings;
mod shell;
mod sounds;
mod toasts;
mod tray;
mod updates;
mod usage_limits;
mod wakes;

use beacon_core::BACKGROUND_ARG;
use feed::Feed;
use shell::{Action, Shell};
use tauri::{Manager, RunEvent, WindowEvent};

fn parse_options(mut arguments: impl Iterator<Item = String>) -> Result<(), String> {
    match arguments.find(|argument| argument != BACKGROUND_ARG) {
        Some(other) => Err(format!("unknown option {other}; expected {BACKGROUND_ARG}")),
        None => Ok(()),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    parse_options(std::env::args().skip(1))?;
    let feed = Feed::new(
        beacon_core::home_dir()
            .ok_or("cannot locate the Beacon home: set BEACON_HOME or LOCALAPPDATA")?,
    );
    if let Err(error) = applog::init(&feed.home) {
        eprintln!("cannot open the app log: {error}");
    }
    let mut builder = tauri::Builder::default();
    if std::env::var_os("BEACON_HOME").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            if !arguments.iter().any(|argument| argument == BACKGROUND_ARG) {
                shell::post(app, Action::OpenPanel)
            }
        }));
    }
    builder
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(feed.clone())
        .invoke_handler(tauri::generate_handler![
            panel::get_detail,
            panel::get_ended,
            panel::get_history,
            panel::show_transcript,
            panel::acknowledge,
            panel::dismiss,
            panel::undismiss,
            panel::decide,
            panel::snooze,
            panel::unsnooze,
            panel::refresh_usage,
            panel::close_panel,
            panel::set_panel_height,
            jump::jump,
            jump::send_prompt_to_window,
            panel::queue_prompt,
            panel::cancel_prompt,
            panel::set_config,
            settings::hooks_status,
            settings::hooks_plan,
            settings::hooks_apply,
            settings::accounts_status,
            settings::add_account,
            settings::remove_account,
            settings::probe_account_usage,
            settings::set_ui_settings,
            settings::set_hotkey_paused,
            settings::preview_attention,
            settings::open_logs_folder,
            settings::app_info,
            settings::get_overlay,
            settings::set_style,
            settings::set_display,
            settings::set_display_avoided,
            settings::set_overlay_position,
            settings::get_cards,
            settings::set_cards,
            settings::quit_app,
            away::get_away,
            away::set_away,
            away::test_away,
            alerts::get_alerts,
            alerts::clear_alerts,
            updates::find_update,
            updates::open_update,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                shell::post(window.app_handle(), Action::ClosePanel);
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            platform::pill::create(feed.home.clone(), |event| {
                shell::dispatch(Action::Pill(event))
            })?;
            let tray = tray::build(&handle, feed.home.clone())?;
            shell::install(Shell::new(handle.clone(), feed.clone(), tray));
            toasts::start(handle.clone(), feed.home.clone());
            if let Err(error) = settings::register_hotkey(&handle, &positions::hotkey(&feed.home)) {
                log_error!("{error}");
            }
            if settings::is_installed(&std::env::current_exe()?)
                && let Err(error) = settings::apply_start_mode(
                    &feed.home,
                    positions::ui_settings(&feed.home).start_mode,
                    settings::RUN_KEY,
                )
            {
                log_error!("cannot apply the start mode: {error}");
            }
            let publisher = handle.clone();
            let notifier = handle.clone();
            feed.start(
                move |snapshot| shell::post(&publisher, Action::Snapshot(snapshot)),
                move |notice| shell::post(&notifier, Action::Notice(notice)),
            )?;
            shell::dispatch(Action::Recheck);
            Ok(())
        })
        .build(tauri::generate_context!())?
        .run(|_, event| {
            if let RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit();
            }
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn parsed(arguments: &[&str]) -> Result<(), String> {
        parse_options(arguments.iter().map(|argument| argument.to_string()))
    }

    fn listed(source: &str, opening: &str) -> BTreeSet<String> {
        source
            .split_once(opening)
            .and_then(|(_, rest)| rest.split_once(']'))
            .unwrap()
            .0
            .split(',')
            .filter_map(|item| item.trim().trim_matches('"').rsplit("::").next())
            .filter(|name| !name.is_empty())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn every_handled_command_is_in_the_build_manifest_and_allowed_for_the_panel() {
        let handled = listed(include_str!("main.rs"), "generate_handler![");
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/panel.json")).unwrap();
        let allowed: BTreeSet<String> = capability["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|permission| permission.as_str()?.strip_prefix("allow-"))
            .map(|name| name.replace('-', "_"))
            .collect();
        assert!(handled.contains("undismiss"));
        assert_eq!(listed(include_str!("../build.rs"), ".commands(&["), handled);
        assert_eq!(allowed, handled);
    }

    #[test]
    fn known_options_still_parse_and_unknown_ones_still_fail() {
        parsed(&["--background"]).unwrap();
        assert!(
            parsed(&["--wat"])
                .unwrap_err()
                .contains("unknown option --wat")
        );
    }
}
