use crate::preview::one_line;
use crate::server::write_atomic;
use crate::session::{Provider, Session, display_title};
use crate::state::SessionState;
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const HISTORY_FILE: &str = "history.jsonl";
const MAX_BYTES: u64 = 2 * 1024 * 1024;
const EXCERPT_CHARS: usize = 200;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tally {
    #[serde(skip)]
    pub since_ms: u64,
    pub started_ms: u64,
    pub working_ms: u64,
    pub waiting_ms: u64,
    pub archived_ended_ms: Option<u64>,
    pub counted_tokens: u64,
    pub counted_cost_usd: f64,
}

impl Tally {
    pub fn start(now_ms: u64) -> Tally {
        Tally {
            since_ms: now_ms,
            started_ms: now_ms,
            ..Tally::default()
        }
    }

    pub fn advance(&mut self, state: SessionState, now_ms: u64) {
        if self.started_ms == 0 {
            self.started_ms = now_ms;
        }
        if self.since_ms != 0 {
            let elapsed = now_ms.saturating_sub(self.since_ms);
            if state == SessionState::Working {
                self.working_ms += elapsed;
            } else if state.needs_attention() {
                self.waiting_ms += elapsed;
            }
        }
        self.since_ms = now_ms;
    }
}

impl PartialEq for Tally {
    fn eq(&self, other: &Tally) -> bool {
        (
            self.started_ms,
            self.working_ms,
            self.waiting_ms,
            self.archived_ended_ms,
            self.counted_tokens,
            self.counted_cost_usd,
        ) == (
            other.started_ms,
            other.working_ms,
            other.waiting_ms,
            other.archived_ended_ms,
            other.counted_tokens,
            other.counted_cost_usd,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub session_id: String,
    pub provider: Provider,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub started_ms: u64,
    pub ended_ms: u64,
    pub working_ms: u64,
    pub waiting_ms: u64,
    pub tokens: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript_path: Option<String>,
}

pub fn archive(session: &mut Session) -> Option<HistoryEntry> {
    let ended_ms = session.ended_ms.filter(|ended_ms| {
        session.state == SessionState::Ended
            && session.event_count > 0
            && session.tally.archived_ended_ms != Some(*ended_ms)
    })?;
    let tokens_total = session
        .usage
        .as_ref()
        .map_or(0, |usage| usage.input_tokens + usage.output_tokens);
    let cost_total = session
        .usage
        .as_ref()
        .and_then(|usage| usage.reported_cost_usd);
    let tally = session.tally.clone();
    let entry = HistoryEntry {
        session_id: session.session_id.clone(),
        provider: session.provider,
        title: display_title(session),
        account: session.account.clone(),
        project: session.project.clone(),
        cwd: session.cwd.clone(),
        branch: session.branch.clone(),
        started_ms: if tally.started_ms == 0 {
            ended_ms.saturating_sub(tally.working_ms + tally.waiting_ms)
        } else {
            tally.started_ms.min(ended_ms)
        },
        ended_ms,
        working_ms: tally.working_ms,
        waiting_ms: tally.waiting_ms,
        tokens: tokens_total.saturating_sub(tally.counted_tokens),
        cost_usd: cost_total.map(|total| (total - tally.counted_cost_usd).max(0.0)),
        last_message: session
            .last_message_preview
            .as_deref()
            .map(|message| one_line(message, EXCERPT_CHARS)),
        transcript_path: session.transcript_path.clone(),
    };
    session.tally = Tally {
        archived_ended_ms: Some(ended_ms),
        counted_tokens: tokens_total,
        counted_cost_usd: cost_total.unwrap_or(tally.counted_cost_usd),
        ..Tally::default()
    };
    Some(entry)
}

pub struct History {
    file: Option<PathBuf>,
    entries: Vec<HistoryEntry>,
    bytes: u64,
    max_bytes: u64,
}

impl History {
    pub fn in_memory() -> History {
        History {
            file: None,
            entries: Vec::new(),
            bytes: 0,
            max_bytes: MAX_BYTES,
        }
    }

    pub fn open(home: &Path) -> io::Result<History> {
        History::open_capped(home, MAX_BYTES)
    }

    pub fn open_capped(home: &Path, max_bytes: u64) -> io::Result<History> {
        let path = home.join(HISTORY_FILE);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error),
        };
        if bytes.last().is_some_and(|last| *last != b'\n') {
            OpenOptions::new()
                .append(true)
                .open(&path)?
                .write_all(b"\n")?;
        }
        let mut history = History {
            file: Some(path),
            entries: String::from_utf8_lossy(&bytes)
                .lines()
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect(),
            bytes: bytes.len() as u64,
            max_bytes,
        };
        if history.bytes > max_bytes {
            history.compact()?;
        }
        Ok(history)
    }

    pub fn append(&mut self, entry: HistoryEntry) -> io::Result<()> {
        let mut line = serde_json::to_string(&entry)?;
        line.push('\n');
        self.bytes += line.len() as u64;
        self.entries.push(entry);
        if let Some(path) = &self.file {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?
                .write_all(line.as_bytes())?;
        }
        if self.bytes > self.max_bytes {
            self.compact()?;
        }
        Ok(())
    }

    pub fn newest_first(&self, limit: usize) -> Vec<HistoryEntry> {
        self.entries.iter().rev().take(limit).cloned().collect()
    }

    fn compact(&mut self) -> io::Result<()> {
        let keep_bytes = self.max_bytes / 4 * 3;
        let mut kept_bytes = 0;
        let mut first_kept = self.entries.len();
        for (index, entry) in self.entries.iter().enumerate().rev() {
            let len = serde_json::to_string(entry)?.len() as u64 + 1;
            if kept_bytes + len > keep_bytes {
                break;
            }
            kept_bytes += len;
            first_kept = index;
        }
        self.entries.drain(..first_kept);
        self.bytes = kept_bytes;
        if let Some(path) = &self.file {
            let mut text = String::new();
            for entry in &self.entries {
                text.push_str(&serde_json::to_string(entry)?);
                text.push('\n');
            }
            write_atomic(path, text.as_bytes())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::{SessionUsage, UsageStatus};

    fn temp_home(name: &str) -> PathBuf {
        let home =
            std::env::temp_dir().join(format!("beacon-history-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        home
    }

    fn entry(id: &str, ended_ms: u64) -> HistoryEntry {
        HistoryEntry {
            session_id: id.to_string(),
            provider: Provider::Claude,
            title: format!("Session {id}"),
            account: None,
            project: Some("beacon".to_string()),
            cwd: None,
            branch: None,
            started_ms: ended_ms - 1000,
            ended_ms,
            working_ms: 700,
            waiting_ms: 300,
            tokens: 10,
            cost_usd: Some(0.5),
            last_message: Some("done".to_string()),
            transcript_path: None,
        }
    }

    fn usage(tokens: u64, cost: f64) -> SessionUsage {
        SessionUsage {
            input_tokens: tokens,
            output_tokens: 0,
            cache_creation_tokens: 0,
            cache_read_tokens: 0,
            context_tokens: 0,
            subagent_tokens: 0,
            reported_cost_usd: Some(cost),
            model: None,
            updated_ms: 0,
            status: UsageStatus::Ok,
        }
    }

    #[test]
    fn working_and_waiting_time_are_counted_by_the_state_left() {
        let mut tally = Tally::start(1000);
        tally.advance(SessionState::Starting, 2000);
        tally.advance(SessionState::Working, 5000);
        tally.advance(SessionState::NeedsPermission, 6000);
        tally.advance(SessionState::Done, 9000);
        tally.advance(SessionState::Idle, 10_000);
        tally.advance(SessionState::Working, 10_500);
        assert_eq!((tally.working_ms, tally.waiting_ms), (3500, 4000));
        assert_eq!(tally.started_ms, 1000);
    }

    #[test]
    fn a_restart_does_not_count_the_downtime() {
        let restored: Tally =
            serde_json::from_str(&serde_json::to_string(&Tally::start(1000)).unwrap()).unwrap();
        assert_eq!(restored.since_ms, 0);
        let mut tally = restored;
        tally.advance(SessionState::Working, 900_000);
        assert_eq!(tally.working_ms, 0);
        tally.advance(SessionState::Working, 901_000);
        assert_eq!(tally.working_ms, 1000);
    }

    fn ended_session() -> Session {
        let mut session = Session::new("abc", 1000);
        session.event_count = 3;
        session.project = Some("beacon".to_string());
        session.set_transcript(
            r"C:\Users\x\.claude-profiles\personal\projects\p\abc.jsonl".to_string(),
        );
        session.set_preview("All done");
        session.usage = Some(usage(100, 2.0));
        session.tally.working_ms = 4000;
        session.tally.waiting_ms = 1000;
        session.state = SessionState::Ended;
        session.ended_ms = Some(9000);
        session
    }

    #[cfg(windows)]
    #[test]
    fn an_ended_session_is_archived_once_with_its_totals() {
        let mut session = ended_session();
        let archived = archive(&mut session).unwrap();
        assert_eq!(archived.title, "beacon");
        assert_eq!(archived.account.as_deref(), Some("personal"));
        assert_eq!(archived.started_ms, 1000);
        assert_eq!(archived.ended_ms, 9000);
        assert_eq!((archived.working_ms, archived.waiting_ms), (4000, 1000));
        assert_eq!(archived.tokens, 100);
        assert_eq!(archived.cost_usd, Some(2.0));
        assert_eq!(archived.last_message.as_deref(), Some("All done"));
        assert_eq!(archive(&mut session), None);
    }

    #[test]
    fn a_resumed_session_archives_only_what_is_new() {
        let mut session = ended_session();
        archive(&mut session).unwrap();
        session.state = SessionState::Working;
        session.ended_ms = None;
        session.tally.advance(SessionState::Working, 20_000);
        session.tally.advance(SessionState::Working, 23_000);
        session.usage = Some(usage(150, 2.75));
        session.state = SessionState::Ended;
        session.ended_ms = Some(30_000);
        let archived = archive(&mut session).unwrap();
        assert_eq!(archived.started_ms, 20_000);
        assert_eq!(archived.working_ms, 3000);
        assert_eq!(archived.tokens, 50);
        assert_eq!(archived.cost_usd, Some(0.75));
    }

    #[test]
    fn sessions_without_events_or_still_running_are_not_archived() {
        let mut silent = ended_session();
        silent.event_count = 0;
        assert_eq!(archive(&mut silent), None);
        let mut running = ended_session();
        running.state = SessionState::Working;
        running.ended_ms = None;
        assert_eq!(archive(&mut running), None);
    }

    #[test]
    fn appends_are_kept_across_a_reopen_newest_first() {
        let home = temp_home("reopen");
        let mut history = History::open(&home).unwrap();
        for (id, ended) in [("a", 2000), ("b", 3000), ("c", 4000)] {
            history.append(entry(id, ended)).unwrap();
        }
        let reopened = History::open(&home).unwrap();
        let ids: Vec<String> = reopened
            .newest_first(2)
            .into_iter()
            .map(|entry| entry.session_id)
            .collect();
        assert_eq!(ids, ["c", "b"]);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn an_append_adds_one_line_and_never_rewrites_the_file() {
        let home = temp_home("append");
        let mut history = History::open(&home).unwrap();
        history.append(entry("a", 2000)).unwrap();
        let path = home.join(HISTORY_FILE);
        let before = std::fs::read(&path).unwrap();
        history.append(entry("b", 3000)).unwrap();
        let after = std::fs::read(&path).unwrap();
        assert!(after.starts_with(&before));
        assert_eq!(after.iter().filter(|byte| **byte == b'\n').count(), 2);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_torn_last_line_is_skipped_and_the_next_append_starts_a_fresh_line() {
        let home = temp_home("torn");
        let mut history = History::open(&home).unwrap();
        history.append(entry("a", 2000)).unwrap();
        let path = home.join(HISTORY_FILE);
        OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(br#"{"session_id":"half"#)
            .unwrap();
        let mut reopened = History::open(&home).unwrap();
        assert_eq!(reopened.newest_first(10).len(), 1);
        reopened.append(entry("b", 3000)).unwrap();
        assert_eq!(History::open(&home).unwrap().newest_first(10).len(), 2);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_file_is_capped_by_dropping_the_oldest_entries() {
        let home = temp_home("cap");
        let line_len = serde_json::to_string(&entry("000", 2000)).unwrap().len() as u64 + 1;
        let cap = line_len * 10;
        let mut history = History::open_capped(&home, cap).unwrap();
        for index in 0..40u64 {
            history
                .append(entry(&format!("{index:03}"), 2000 + index))
                .unwrap();
        }
        let path = home.join(HISTORY_FILE);
        assert!(std::fs::metadata(&path).unwrap().len() <= cap);
        let kept = History::open_capped(&home, cap).unwrap().newest_first(100);
        assert!(kept.len() >= 5 && kept.len() <= 10);
        assert_eq!(kept[0].session_id, "039");
        assert_eq!(history.newest_first(100), kept);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_smaller_cap_trims_an_existing_file_on_open() {
        let home = temp_home("shrink");
        let mut history = History::open(&home).unwrap();
        for index in 0..20u64 {
            history
                .append(entry(&format!("{index:03}"), 2000 + index))
                .unwrap();
        }
        let line_len = serde_json::to_string(&entry("000", 2000)).unwrap().len() as u64 + 1;
        let trimmed = History::open_capped(&home, line_len * 4).unwrap();
        assert_eq!(trimmed.newest_first(100).len(), 3);
        assert!(std::fs::metadata(home.join(HISTORY_FILE)).unwrap().len() <= line_len * 4);
        std::fs::remove_dir_all(&home).unwrap();
    }
}
