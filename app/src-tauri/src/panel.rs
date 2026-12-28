use crate::feed::{self, Feed};
use crate::geometry::Rect;
use crate::platform::pill;
use crate::shell::{self, Action};
use beacon_core::history::HistoryEntry;
use beacon_core::{Decision, Reply, Request, Session, SessionDetail};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const PANEL: &str = "panel";

pub fn create(
    app: &AppHandle,
    (rect, scale): (Rect, f64),
    initial: &str,
) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, PANEL, WebviewUrl::default())
        .initialization_script(format!("window.__BEACON_INITIAL__ = {initial};"))
        .visible(false)
        .title("Beacon")
        .position(f64::from(rect.left) / scale, f64::from(rect.top) / scale)
        .inner_size(
            f64::from(rect.width()) / scale,
            f64::from(rect.height()) / scale,
        )
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .owner_raw(unsafe { std::mem::transmute_copy(&pill::window()) })
        .resizable(false)
        .shadow(false)
        .focused(false)
        .build()
}

async fn ask(home: PathBuf, request: Request) -> Result<Reply, String> {
    tauri::async_runtime::spawn_blocking(move || feed::request(&home, &request))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn get_detail(
    feed: State<'_, Arc<Feed>>,
    session_id: String,
) -> Result<SessionDetail, String> {
    ask(feed.home.clone(), Request::Detail { session_id })
        .await?
        .detail
        .ok_or_else(|| "Beacon did not return session details.".to_string())
}

#[tauri::command]
pub async fn get_ended(feed: State<'_, Arc<Feed>>) -> Result<Vec<Session>, String> {
    ask(feed.home.clone(), Request::Ended)
        .await?
        .ended
        .ok_or_else(|| "Beacon did not return ended sessions.".to_string())
}

#[tauri::command]
pub async fn get_history(
    feed: State<'_, Arc<Feed>>,
    limit: usize,
) -> Result<Vec<HistoryEntry>, String> {
    ask(feed.home.clone(), Request::History { limit })
        .await?
        .history
        .ok_or_else(|| "Beacon did not return session history.".to_string())
}

#[tauri::command]
pub async fn show_transcript(feed: State<'_, Arc<Feed>>, path: String) -> Result<(), String> {
    let known = ask(feed.home.clone(), Request::History { limit: usize::MAX })
        .await?
        .history
        .unwrap_or_default()
        .iter()
        .any(|entry| entry.transcript_path.as_deref() == Some(path.as_str()));
    if !known || !Path::new(&path).is_file() {
        return Err("That transcript file is no longer available.".to_string());
    }
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn()
        .map(drop)
        .map_err(|error| format!("Could not open the transcript folder: {error}"))
}

#[tauri::command]
pub async fn acknowledge(feed: State<'_, Arc<Feed>>, session_id: String) -> Result<(), String> {
    ask(feed.home.clone(), Request::Acknowledge { session_id })
        .await
        .map(drop)
}

#[tauri::command]
pub async fn dismiss(feed: State<'_, Arc<Feed>>, session_id: String) -> Result<(), String> {
    ask(feed.home.clone(), Request::Dismiss { session_id })
        .await
        .map(drop)
}

#[tauri::command]
pub async fn undismiss(feed: State<'_, Arc<Feed>>, session_id: String) -> Result<(), String> {
    ask(feed.home.clone(), Request::Undismiss { session_id })
        .await
        .map(drop)
}

#[tauri::command]
pub async fn decide(feed: State<'_, Arc<Feed>>, id: u64, decision: Decision) -> Result<(), String> {
    ask(feed.home.clone(), Request::Decide { id, decision })
        .await
        .map(drop)
}

#[tauri::command]
pub async fn queue_prompt(
    feed: State<'_, Arc<Feed>>,
    session_id: String,
    text: String,
) -> Result<(), String> {
    ask(feed.home.clone(), Request::QueuePrompt { session_id, text })
        .await
        .map(drop)
}

#[tauri::command]
pub async fn cancel_prompt(feed: State<'_, Arc<Feed>>, id: u64) -> Result<(), String> {
    ask(feed.home.clone(), Request::CancelPrompt { id })
        .await
        .map(drop)
}

#[tauri::command]
pub async fn snooze(
    feed: State<'_, Arc<Feed>>,
    session_id: Option<String>,
    minutes: u64,
) -> Result<(), String> {
    ask(
        feed.home.clone(),
        Request::Snooze {
            session_id,
            minutes,
        },
    )
    .await
    .map(drop)
}

#[tauri::command]
pub async fn unsnooze(
    feed: State<'_, Arc<Feed>>,
    session_id: Option<String>,
) -> Result<(), String> {
    ask(feed.home.clone(), Request::Unsnooze { session_id })
        .await
        .map(drop)
}

#[tauri::command]
pub async fn refresh_usage(feed: State<'_, Arc<Feed>>) -> Result<(), String> {
    ask(feed.home.clone(), Request::RefreshUsage)
        .await
        .map(drop)
}

#[tauri::command]
pub async fn set_config(
    feed: State<'_, Arc<Feed>>,
    stall_minutes: Option<u64>,
    answer_unattended: Option<bool>,
    clear_finished_minutes: Option<u64>,
) -> Result<(), String> {
    ask(
        feed.home.clone(),
        Request::SetConfig {
            stall_minutes,
            answer_unattended,
            clear_finished_minutes,
        },
    )
    .await
    .map(drop)
}

#[tauri::command]
pub async fn close_panel(app: AppHandle) {
    shell::post(&app, Action::ClosePanel);
}

#[tauri::command]
pub fn set_panel_height(app: AppHandle, height: f64) {
    shell::post(&app, Action::PanelHeight(height));
}
