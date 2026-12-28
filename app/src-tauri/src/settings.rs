use crate::displays::{self, Overlay, Position};
use crate::feed::Feed;
use crate::platform::{self, pill, registry};
use crate::positions::{self, StartMode, Style, UiSettings, UiSettingsChange};
use crate::shell::{self, Action};
use beacon_cli::accounts::{self, AccountView};
use beacon_cli::doctor::{self, HooksStatus};
use beacon_cli::installer::{self, Paths};
use beacon_cli::integrations::Integration;
use beacon_core::accounts as claude_accounts;
use beacon_core::{AUTOSTART_FILE, AccountUsage, Provider, probe_usage};
use graphite_notifications::{Change, Settings as Cards};
use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Beacon";

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HooksAction {
    Install,
    Uninstall,
}

#[derive(Serialize)]
pub struct AppInfo {
    version: &'static str,
    home: PathBuf,
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

fn change_hooks(paths: &Paths, action: HooksAction, apply: bool) -> Result<String, String> {
    match action {
        HooksAction::Install => installer::install(paths, apply),
        HooksAction::Uninstall => installer::uninstall(paths, apply),
    }
}

pub fn is_installed(executable: &Path) -> bool {
    !executable.to_string_lossy().contains(r"\target\")
}

fn login_command(executable: &Path) -> String {
    format!("\"{}\"", executable.display())
}

pub fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    app.global_shortcut()
        .on_shortcut(hotkey, |app, _, event| {
            if event.state() == ShortcutState::Pressed {
                shell::post(app, Action::TogglePanel);
            }
        })
        .map_err(|error| format!("cannot register {hotkey}: {error}"))
}

fn releases_old_hotkey(current: &str, wanted: &str, current_registered: bool) -> bool {
    current != wanted && current_registered
}

fn change_hotkey(app: &AppHandle, current: &str, wanted: &str) -> Result<(), String> {
    let shortcuts = app.global_shortcut();
    if shortcuts.is_registered(wanted) {
        return Ok(());
    }
    register_hotkey(app, wanted)?;
    if releases_old_hotkey(current, wanted, shortcuts.is_registered(current)) {
        shortcuts
            .unregister(current)
            .map_err(|error| format!("cannot release {current}: {error}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn set_hotkey_paused(
    app: AppHandle,
    feed: State<'_, Arc<Feed>>,
    paused: bool,
) -> Result<(), String> {
    let hotkey = positions::hotkey(&feed.home);
    let shortcuts = app.global_shortcut();
    match (paused, shortcuts.is_registered(hotkey.as_str())) {
        (true, true) => shortcuts
            .unregister(hotkey.as_str())
            .map_err(|error| format!("cannot release {hotkey}: {error}")),
        (false, false) => register_hotkey(&app, &hotkey),
        _ => Ok(()),
    }
}

#[tauri::command]
pub async fn hooks_status(
    provider: Option<Provider>,
    account: Option<String>,
) -> Result<HooksStatus, String> {
    blocking(move || provider_hooks_status(provider.unwrap_or_default(), account.as_deref())).await
}

#[tauri::command]
pub async fn hooks_plan(
    action: HooksAction,
    provider: Option<Provider>,
    account: Option<String>,
) -> Result<String, String> {
    blocking(move || {
        change_provider_hooks(
            provider.unwrap_or_default(),
            action,
            false,
            account.as_deref(),
        )
    })
    .await
}

#[tauri::command]
pub async fn hooks_apply(
    action: HooksAction,
    provider: Option<Provider>,
    account: Option<String>,
) -> Result<HooksStatus, String> {
    blocking(move || {
        let provider = provider.unwrap_or_default();
        change_provider_hooks(provider, action, true, account.as_deref())?;
        provider_hooks_status(provider, account.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn accounts_status(feed: State<'_, Arc<Feed>>) -> Result<Vec<AccountView>, String> {
    let home = feed.home.clone();
    blocking(move || Ok(accounts::views(claude_accounts::list(&home)))).await
}

#[tauri::command]
pub async fn add_account(feed: State<'_, Arc<Feed>>, dir: String) -> Result<(), String> {
    let home = feed.home.clone();
    blocking(move || {
        claude_accounts::add_custom(&home, &claude_accounts::list(&home), Path::new(&dir))
    })
    .await
}

#[tauri::command]
pub async fn remove_account(feed: State<'_, Arc<Feed>>, dir: String) -> Result<(), String> {
    let home = feed.home.clone();
    blocking(move || claude_accounts::remove_custom(&home, Path::new(&dir))).await
}

#[tauri::command]
pub async fn probe_account_usage(
    feed: State<'_, Arc<Feed>>,
    dir: String,
) -> Result<AccountUsage, String> {
    let home = feed.home.clone();
    blocking(move || {
        let account = claude_accounts::find(&claude_accounts::list(&home), &dir)?.clone();
        tauri::async_runtime::block_on(probe_usage(&account.config_dir))
            .map_err(|error| format!("usage refresh failed: {error}"))
    })
    .await
}

fn provider_hooks_status(provider: Provider, account: Option<&str>) -> Result<HooksStatus, String> {
    match provider {
        Provider::Claude => Ok(doctor::hooks_status(&accounts::claude_paths(
            None, account,
        )?)),
        provider => Ok(Integration::resolve(provider)?.status()),
    }
}

fn change_provider_hooks(
    provider: Provider,
    action: HooksAction,
    apply: bool,
    account: Option<&str>,
) -> Result<String, String> {
    match provider {
        Provider::Claude => change_hooks(&accounts::claude_paths(None, account)?, action, apply),
        provider => {
            Integration::resolve(provider)?.change(matches!(action, HooksAction::Install), apply)
        }
    }
}

pub fn other_starter(home: &Path) -> Option<String> {
    let program = std::fs::read_to_string(home.join(AUTOSTART_FILE)).ok()?;
    let program = Path::new(program.trim());
    let name = program.file_name()?;
    let this = std::env::current_exe().ok()?;
    (!name.eq_ignore_ascii_case(this.file_name()?) && program.is_file())
        .then(|| name.to_string_lossy().into_owned())
}

pub fn apply_start_mode(home: &Path, mode: StartMode, run_key: &str) -> io::Result<()> {
    let executable = std::env::current_exe()?;
    let marker = home.join(AUTOSTART_FILE);
    if other_starter(home).is_none() {
        if mode == StartMode::Claude {
            std::fs::create_dir_all(home)?;
            std::fs::write(&marker, executable.to_string_lossy().as_bytes())?;
        } else if let Err(error) = std::fs::remove_file(&marker)
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(error);
        }
    }
    match mode {
        StartMode::Login => registry::write_string(run_key, RUN_VALUE, &login_command(&executable)),
        _ => registry::delete_value(run_key, RUN_VALUE),
    }
}

fn change_settings(
    app: &AppHandle,
    home: &Path,
    change: UiSettingsChange,
) -> Result<UiSettings, String> {
    if change.start_mode == Some(StartMode::Claude)
        && let Some(program) = other_starter(home)
    {
        return Err(format!(
            "{program} already starts with your sessions. Turn that off in its settings first."
        ));
    }
    let start_mode_changed = change.start_mode.is_some();
    positions::save_ui_settings(home, change)
        .map_err(|error| format!("cannot save the settings: {error}"))?;
    let settings = positions::ui_settings(home);
    let applied = if start_mode_changed {
        std::env::current_exe()
            .and_then(|executable| {
                if is_installed(&executable) {
                    apply_start_mode(home, settings.start_mode, RUN_KEY)
                } else {
                    Ok(())
                }
            })
            .map_err(|error| format!("Could not apply startup setting: {error}"))
    } else {
        Ok(())
    };
    shell::post(app, Action::SettingsChanged);
    applied.map(|()| settings)
}

#[tauri::command]
pub async fn set_ui_settings(
    app: AppHandle,
    feed: State<'_, Arc<Feed>>,
    change: UiSettingsChange,
) -> Result<UiSettings, String> {
    if let Some(hotkey) = &change.hotkey {
        change_hotkey(&app, &positions::hotkey(&feed.home), hotkey)?;
    }
    change_settings(&app, &feed.home, change)
}

#[tauri::command]
pub async fn preview_attention(app: AppHandle) {
    shell::post(&app, Action::PreviewAttention);
}

#[tauri::command]
pub async fn open_logs_folder(feed: State<'_, Arc<Feed>>) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(feed.home.join("logs"))
        .spawn()
        .map(drop)
        .map_err(|error| format!("cannot open the logs folder: {error}"))
}

#[tauri::command]
pub fn get_overlay(feed: State<'_, Arc<Feed>>) -> Overlay {
    displays::overlay(
        &platform::monitors(),
        &positions::display_choice(&feed.home),
        positions::style(&feed.home),
        pill::position(),
    )
}

#[tauri::command]
pub fn set_style(style: Style) {
    shell::dispatch(Action::SetStyle(style));
}

#[tauri::command]
pub fn set_display(id: String) {
    shell::dispatch(Action::ShowOn(id));
}

#[tauri::command]
pub fn set_display_avoided(feed: State<'_, Arc<Feed>>, id: String, avoided: bool) {
    if positions::display_choice(&feed.home)
        .avoid_displays
        .contains(&id)
        != avoided
    {
        shell::dispatch(Action::ToggleAvoided(id));
    }
}

#[tauri::command]
pub fn set_overlay_position(position: String) -> Result<(), String> {
    shell::dispatch(
        match displays::position(&position)
            .ok_or_else(|| format!("unknown overlay position {position}"))?
        {
            Position::Edge(edge) => Action::MoveToEdge(edge),
            Position::Corner(corner) => Action::MoveToCorner(corner),
        },
    );
    Ok(())
}

#[tauri::command]
pub async fn get_cards() -> Cards {
    Cards::load()
}

#[tauri::command]
pub async fn set_cards(change: Change) -> Result<Cards, String> {
    Cards::change(|cards| cards.apply(change))
        .map_err(|error| format!("cannot save the notification settings: {error}"))?;
    graphite_notifications::example();
    Ok(Cards::load())
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    shell::post(&app, Action::Quit);
}

#[tauri::command]
pub async fn app_info(feed: State<'_, Arc<Feed>>) -> Result<AppInfo, String> {
    Ok(AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        home: feed.home.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use beacon_cli::doctor::HooksState;

    #[test]
    fn the_login_command_quotes_the_executable_path() {
        assert_eq!(
            login_command(Path::new(r"C:\Program Files\Beacon\beacon-app.exe")),
            r#""C:\Program Files\Beacon\beacon-app.exe""#
        );
    }

    #[test]
    fn changing_the_hotkey_releases_the_old_one_only_when_it_is_held_and_different() {
        assert!(releases_old_hotkey("Ctrl+B", "Ctrl+N", true));
        assert!(!releases_old_hotkey("Ctrl+B", "Ctrl+N", false));
        assert!(!releases_old_hotkey("Ctrl+B", "Ctrl+B", true));
    }

    #[test]
    fn a_build_under_target_is_not_the_installed_beacon() {
        assert!(!is_installed(Path::new(
            r"C:\src\beacon\target\fast\beacon-app.exe"
        )));
        assert!(is_installed(Path::new(
            r"C:\Users\x\AppData\Local\Beacon\beacon-app.exe"
        )));
    }

    #[test]
    fn the_start_mode_keeps_exactly_one_of_the_marker_and_the_run_value() {
        let run_key = format!(r"Software\Beacon-test-run-{}", std::process::id());
        assert!(
            !registry::tests::has_value(&run_key, RUN_VALUE).unwrap(),
            "a Beacon Run value already exists; this test would replace it"
        );
        let home = std::env::temp_dir().join(format!("beacon-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let marker = home.join(AUTOSTART_FILE);
        apply_start_mode(&home, StartMode::Claude, &run_key).unwrap();
        assert_eq!(
            std::fs::read_to_string(&marker).unwrap(),
            std::env::current_exe().unwrap().to_string_lossy()
        );
        apply_start_mode(&home, StartMode::Login, &run_key).unwrap();
        let registered = registry::tests::has_value(&run_key, RUN_VALUE);
        let marker_after_login = marker.exists();
        apply_start_mode(&home, StartMode::Claude, &run_key).unwrap();
        assert!(registered.unwrap());
        assert!(!marker_after_login);
        assert!(!registry::tests::has_value(&run_key, RUN_VALUE).unwrap());
        assert!(marker.exists());
        apply_start_mode(&home, StartMode::Manual, &run_key).unwrap();
        assert!(!marker.exists());
        assert!(!registry::tests::has_value(&run_key, RUN_VALUE).unwrap());
        apply_start_mode(&home, StartMode::Manual, &run_key).unwrap();
        std::fs::remove_dir_all(&home).unwrap();
        registry::tests::delete_key(&run_key).unwrap();
    }

    #[test]
    fn a_marker_that_names_another_installed_app_is_left_alone() {
        let run_key = format!(r"Software\Beacon-test-other-{}", std::process::id());
        let home = std::env::temp_dir().join(format!("beacon-other-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let marker = home.join(AUTOSTART_FILE);
        let other = home.join("lattice.exe");
        let named = other.display().to_string();
        std::fs::write(&other, "").unwrap();
        std::fs::write(&marker, &named).unwrap();
        assert_eq!(other_starter(&home).as_deref(), Some("lattice.exe"));
        assert_eq!(positions::ui_settings(&home).start_mode, StartMode::Manual);
        for mode in [StartMode::Claude, StartMode::Manual, StartMode::Login] {
            apply_start_mode(&home, mode, &run_key).unwrap();
            assert_eq!(std::fs::read_to_string(&marker).unwrap(), named);
        }
        std::fs::remove_file(&other).unwrap();
        assert_eq!(other_starter(&home), None);
        assert_eq!(positions::ui_settings(&home).start_mode, StartMode::Claude);
        apply_start_mode(&home, StartMode::Claude, &run_key).unwrap();
        assert_ne!(std::fs::read_to_string(&marker).unwrap(), named);
        std::fs::remove_dir_all(&home).unwrap();
        registry::tests::delete_key(&run_key).unwrap();
    }

    #[test]
    fn the_plan_writes_nothing_and_apply_installs_then_restores_the_file() {
        let root = std::env::temp_dir().join(format!("beacon-app-hooks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths {
            settings: root.join("claude").join("settings.json"),
            home: root.join("home"),
            helper_source: root.join("beacon-hook.exe"),
            managed_dir: root.join("managed"),
        };
        std::fs::create_dir_all(paths.settings.parent().unwrap()).unwrap();
        std::fs::write(&paths.helper_source, b"stand-in helper").unwrap();
        let original = b"{\n  \"model\": \"opus\"\n}\n".to_vec();
        std::fs::write(&paths.settings, &original).unwrap();
        let plan = change_hooks(&paths, HooksAction::Install, false).unwrap();
        assert!(plan.contains("+  \"hooks\": {"), "{plan}");
        assert!(plan.ends_with("Nothing was changed. Run again with --yes to install.\n"));
        assert_eq!(std::fs::read(&paths.settings).unwrap(), original);
        assert_eq!(doctor::hooks_status(&paths).state, HooksState::NotInstalled);
        change_hooks(&paths, HooksAction::Install, true).unwrap();
        assert_eq!(doctor::hooks_status(&paths).state, HooksState::Installed);
        assert_ne!(std::fs::read(&paths.settings).unwrap(), original);
        let plan = change_hooks(&paths, HooksAction::Uninstall, false).unwrap();
        assert!(plan.ends_with("Nothing was changed. Run again with --yes to uninstall.\n"));
        assert_eq!(doctor::hooks_status(&paths).state, HooksState::Installed);
        change_hooks(&paths, HooksAction::Uninstall, true).unwrap();
        assert_eq!(std::fs::read(&paths.settings).unwrap(), original);
        assert_eq!(doctor::hooks_status(&paths).state, HooksState::NotInstalled);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
