use crate::feed::Feed;
use crate::shell::{self, Action};
use beacon_core::SessionState;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, State};

const ALERTS_FILE: &str = "alerts.json";
const KEPT: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Permission,
    Question,
    Plan,
    Input,
    Stalled,
    Error,
    Done,
    Usage,
}

impl AlertKind {
    pub fn of(state: SessionState) -> Option<AlertKind> {
        match state {
            SessionState::NeedsPermission => Some(AlertKind::Permission),
            SessionState::NeedsAnswer => Some(AlertKind::Question),
            SessionState::NeedsPlanApproval => Some(AlertKind::Plan),
            SessionState::NeedsMcpInput => Some(AlertKind::Input),
            SessionState::Stalled => Some(AlertKind::Stalled),
            SessionState::Error => Some(AlertKind::Error),
            SessionState::Done => Some(AlertKind::Done),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertEntry {
    pub t_ms: u64,
    pub kind: AlertKind,
    pub session_id: Option<String>,
    pub session: String,
    pub what: String,
    pub detail: String,
}

pub struct AlertLog {
    path: PathBuf,
    entries: VecDeque<AlertEntry>,
}

impl AlertLog {
    pub fn load(home: &Path) -> AlertLog {
        let path = home.join(ALERTS_FILE);
        let entries = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        AlertLog { path, entries }
    }

    pub fn newest_first(&self) -> Vec<AlertEntry> {
        self.entries.iter().rev().cloned().collect()
    }

    pub fn record(&mut self, entries: impl IntoIterator<Item = AlertEntry>) -> io::Result<()> {
        let before = self.entries.len();
        self.entries.extend(entries);
        if self.entries.len() == before {
            return Ok(());
        }
        while self.entries.len() > KEPT {
            self.entries.pop_front();
        }
        self.save()
    }

    pub fn clear(&mut self) -> io::Result<()> {
        self.entries.clear();
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        if let Some(home) = self.path.parent() {
            std::fs::create_dir_all(home)?;
        }
        beacon_core::write_atomic(&self.path, &serde_json::to_vec(&self.entries)?)
    }
}

#[tauri::command]
pub fn get_alerts(feed: State<'_, Arc<Feed>>) -> Vec<AlertEntry> {
    AlertLog::load(&feed.home).newest_first()
}

#[tauri::command]
pub fn clear_alerts(app: AppHandle) {
    shell::post(&app, Action::ClearAlerts);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let home =
            std::env::temp_dir().join(format!("beacon-alerts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        home
    }

    fn entry(t_ms: u64) -> AlertEntry {
        AlertEntry {
            t_ms,
            kind: AlertKind::Permission,
            session_id: Some(format!("s{t_ms}")),
            session: "project".to_string(),
            what: "needs permission".to_string(),
            detail: "Running npm test".to_string(),
        }
    }

    #[test]
    fn alerts_survive_a_restart_newest_first() {
        let home = home("restart");
        let mut log = AlertLog::load(&home);
        assert!(log.newest_first().is_empty());
        log.record([entry(1), entry(2)]).unwrap();
        log.record([entry(3)]).unwrap();
        let reloaded = AlertLog::load(&home);
        assert_eq!(
            reloaded
                .newest_first()
                .iter()
                .map(|alert| alert.t_ms)
                .collect::<Vec<_>>(),
            [3, 2, 1]
        );
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn only_the_last_fifty_alerts_are_kept() {
        let home = home("cap");
        let mut log = AlertLog::load(&home);
        log.record((1..=60).map(entry)).unwrap();
        let kept = AlertLog::load(&home).newest_first();
        assert_eq!(kept.len(), 50);
        assert_eq!(kept.first().unwrap().t_ms, 60);
        assert_eq!(kept.last().unwrap().t_ms, 11);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn recording_nothing_writes_nothing_and_clearing_empties_the_file() {
        let home = home("clear");
        let mut log = AlertLog::load(&home);
        log.record([]).unwrap();
        assert!(!home.join(ALERTS_FILE).exists());
        log.record([entry(1)]).unwrap();
        log.clear().unwrap();
        assert!(AlertLog::load(&home).newest_first().is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_damaged_file_starts_an_empty_history() {
        let home = home("damaged");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join(ALERTS_FILE), b"{not json").unwrap();
        assert!(AlertLog::load(&home).newest_first().is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn states_map_to_the_alert_they_raise() {
        assert_eq!(
            AlertKind::of(SessionState::NeedsPermission),
            Some(AlertKind::Permission)
        );
        assert_eq!(AlertKind::of(SessionState::Done), Some(AlertKind::Done));
        assert_eq!(AlertKind::of(SessionState::Working), None);
    }
}
