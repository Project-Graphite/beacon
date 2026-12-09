use crate::feed::Feed;
use crate::platform;
use crate::shell::{self, Action};
use crate::toasts::{Alert, verb};
use beacon_core::{SessionState, Snapshot, now_ms};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{self, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, State};

const AWAY_FILE: &str = "away.json";
const IDLE_MINUTES: [u64; 6] = [1, 2, 5, 10, 15, 30];
const DEFAULT_IDLE_MINUTES: u64 = 5;
const COALESCE: Duration = Duration::from_secs(5);
const MIN_GAP: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_secs(10);
const DETAIL_CHARS: usize = 160;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Service {
    #[default]
    Ntfy,
    Webhook,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AwaySettings {
    pub enabled: bool,
    pub service: Service,
    pub url: String,
    pub token: String,
    pub idle_minutes: u64,
}

impl Default for AwaySettings {
    fn default() -> AwaySettings {
        AwaySettings {
            enabled: false,
            service: Service::default(),
            url: String::new(),
            token: String::new(),
            idle_minutes: DEFAULT_IDLE_MINUTES,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AwayView {
    enabled: bool,
    service: Service,
    url: String,
    has_token: bool,
    idle_minutes: u64,
}

#[derive(Debug, Default, Deserialize)]
pub struct AwayChange {
    pub enabled: Option<bool>,
    pub service: Option<Service>,
    pub url: Option<String>,
    pub token: Option<String>,
    pub idle_minutes: Option<u64>,
}

impl AwaySettings {
    pub fn load(home: &Path) -> AwaySettings {
        std::fs::read(home.join(AWAY_FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn view(&self) -> AwayView {
        AwayView {
            enabled: self.enabled,
            service: self.service,
            url: self.url.clone(),
            has_token: !self.token.is_empty(),
            idle_minutes: self.idle_minutes,
        }
    }

    pub fn changed(&self, change: AwayChange) -> Result<AwaySettings, String> {
        let mut next = self.clone();
        if let Some(enabled) = change.enabled {
            next.enabled = enabled;
        }
        if let Some(service) = change.service {
            next.service = service;
        }
        if let Some(url) = change.url {
            next.url = url.trim().to_string();
        }
        if let Some(token) = change.token {
            next.token = token.trim().to_string();
        }
        if let Some(minutes) = change.idle_minutes {
            if !IDLE_MINUTES.contains(&minutes) {
                return Err(format!("{minutes} minutes is not an idle choice"));
            }
            next.idle_minutes = minutes;
        }
        if !next.url.is_empty() {
            next.validate_url()?;
        } else if next.enabled {
            return Err("Enter the URL to send alerts to first".to_string());
        }
        Ok(next)
    }

    fn validate_url(&self) -> Result<(), String> {
        self.url
            .strip_prefix("https://")
            .or_else(|| self.url.strip_prefix("http://"))
            .filter(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
            .ok_or("The URL must start with http:// or https://")?;
        if self.service == Service::Ntfy && ntfy_target(&self.url).is_none() {
            return Err(
                "Enter the full topic URL, for example https://ntfy.sh/my-topic".to_string(),
            );
        }
        Ok(())
    }

    pub fn save(&self, home: &Path) -> io::Result<()> {
        std::fs::create_dir_all(home)?;
        beacon_core::write_atomic(&home.join(AWAY_FILE), &serde_json::to_vec_pretty(self)?)
    }

    pub fn is_away(&self, idle: Duration, locked: bool) -> bool {
        locked || idle >= Duration::from_secs(self.idle_minutes * 60)
    }
}

fn ntfy_target(url: &str) -> Option<(String, String)> {
    let trimmed = url.trim_end_matches('/');
    let (base, topic) = trimmed.rsplit_once('/')?;
    let host = base.split_once("://")?.1;
    (!host.is_empty() && !topic.is_empty() && !topic.contains(['?', '#']))
        .then(|| (format!("{base}/"), topic.to_string()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    pub title: String,
    pub message: String,
    pub sessions: Vec<PushSession>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushSession {
    pub session_id: String,
    pub project: Option<String>,
    pub title: String,
    pub needs: &'static str,
    pub detail: String,
}

fn truncated(text: &str) -> String {
    text.chars().take(DETAIL_CHARS).collect()
}

impl Push {
    pub fn test() -> Push {
        Push {
            title: "Beacon test".to_string(),
            message: "Away alerts are working.".to_string(),
            sessions: Vec::new(),
        }
    }

    pub fn of(alerts: &[Alert]) -> Push {
        let sessions: Vec<PushSession> = alerts
            .iter()
            .map(|alert| PushSession {
                session_id: alert.session_id.clone(),
                project: alert.project.clone(),
                title: alert.name.clone(),
                needs: verb(alert.state).unwrap_or("needs you"),
                detail: truncated(
                    alert
                        .request
                        .as_deref()
                        .or(alert.activity.as_deref())
                        .unwrap_or_default(),
                ),
            })
            .collect();
        match sessions.as_slice() {
            [single] => {
                let project = single.project.as_deref().unwrap_or(&single.title);
                Push {
                    title: format!("{project} {}", single.needs),
                    message: [
                        Some(single.title.as_str()).filter(|title| *title != project),
                        Some(single.detail.as_str()).filter(|detail| !detail.is_empty()),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("\n"),
                    sessions,
                }
            }
            several => Push {
                title: format!("{} sessions need you", several.len()),
                message: several
                    .iter()
                    .map(|session| {
                        let project = session.project.as_deref().unwrap_or(&session.title);
                        if project == session.title {
                            format!("{project} {}", session.needs)
                        } else {
                            format!("{project} / {} {}", session.title, session.needs)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                sessions,
            },
        }
    }

    fn body(&self, settings: &AwaySettings) -> Result<Value, String> {
        match settings.service {
            Service::Ntfy => {
                let (_, topic) = ntfy_target(&settings.url)
                    .ok_or("The ntfy URL needs a topic, for example https://ntfy.sh/my-topic")?;
                Ok(json!({
                    "topic": topic,
                    "title": self.title,
                    "message": self.message,
                    "priority": 4,
                    "tags": ["bell"],
                }))
            }
            Service::Webhook => Ok(json!({
                "event": "needs_you",
                "title": self.title,
                "message": self.message,
                "sent_at_ms": now_ms(),
                "sessions": self.sessions.iter().map(|session| json!({
                    "session_id": session.session_id,
                    "project": session.project,
                    "title": session.title,
                    "needs": session.needs,
                    "detail": session.detail,
                })).collect::<Vec<_>>(),
            })),
        }
    }
}

fn quoted(value: &str) -> String {
    let mut text = String::with_capacity(value.len() + 2);
    text.push('"');
    for character in value.chars() {
        match character {
            '\\' => text.push_str("\\\\"),
            '"' => text.push_str("\\\""),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            other => text.push(other),
        }
    }
    text.push('"');
    text
}

fn curl_config(settings: &AwaySettings, push: &Push) -> Result<String, String> {
    let url = match settings.service {
        Service::Ntfy => {
            ntfy_target(&settings.url)
                .ok_or("The ntfy URL needs a topic, for example https://ntfy.sh/my-topic")?
                .0
        }
        Service::Webhook => settings.url.clone(),
    };
    let mut lines = vec![
        "silent".to_string(),
        "show-error".to_string(),
        "fail".to_string(),
        "connect-timeout = 10".to_string(),
        "max-time = 20".to_string(),
        format!("url = {}", quoted(&url)),
        format!("header = {}", quoted("Content-Type: application/json")),
    ];
    if !settings.token.is_empty() {
        lines.push(format!(
            "header = {}",
            quoted(&format!("Authorization: Bearer {}", settings.token))
        ));
    }
    lines.push(format!(
        "data-raw = {}",
        quoted(&push.body(settings)?.to_string())
    ));
    Ok(lines.join("\n"))
}

fn curl_path() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into()))
        .join("System32")
        .join("curl.exe")
}

fn without_secrets(text: &str, settings: &AwaySettings) -> String {
    [settings.token.as_str(), settings.url.as_str()]
        .into_iter()
        .filter(|secret| !secret.is_empty())
        .fold(text.trim().to_string(), |text, secret| {
            text.replace(secret, "***")
        })
}

pub fn send(settings: &AwaySettings, push: &Push) -> Result<(), String> {
    let config = curl_config(settings, push)?;
    let mut child = Command::new(curl_path())
        .args(["-K", "-"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start curl.exe: {error}"))?;
    child
        .stdin
        .take()
        .ok_or("cannot reach curl.exe")?
        .write_all(config.as_bytes())
        .map_err(|error| format!("cannot hand the request to curl.exe: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("curl.exe did not finish: {error}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(without_secrets(
            &String::from_utf8_lossy(&output.stderr),
            settings,
        ))
    }
}

pub fn send_in_background(settings: AwaySettings, push: Push) {
    std::thread::spawn(move || {
        if let Err(error) = send(&settings, &push) {
            log_error!("the away alert was not sent: {error}");
        }
    });
}

#[derive(Debug, Default)]
pub struct AwayGate {
    waiting: Vec<Alert>,
    ready_since: Option<Instant>,
    last_sent: Option<Instant>,
}

impl AwayGate {
    pub fn add(&mut self, alerts: impl IntoIterator<Item = Alert>) {
        for alert in alerts {
            self.waiting
                .retain(|waiting| waiting.session_id != alert.session_id);
            self.waiting.push(alert);
        }
    }

    pub fn keep_only(&mut self, still_needed: impl Fn(&Alert) -> bool) {
        self.waiting.retain(still_needed);
    }

    pub fn clear(&mut self) {
        self.waiting.clear();
        self.ready_since = None;
    }

    pub fn is_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    pub fn due(&mut self, away: bool, now: Instant) -> Option<Vec<Alert>> {
        if !away || self.waiting.is_empty() {
            self.ready_since = None;
            return None;
        }
        let since = *self.ready_since.get_or_insert(now);
        let rested = self
            .last_sent
            .is_none_or(|sent| now.duration_since(sent) >= MIN_GAP);
        if now.duration_since(since) < COALESCE || !rested {
            return None;
        }
        self.ready_since = None;
        self.last_sent = Some(now);
        Some(std::mem::take(&mut self.waiting))
    }
}

pub struct Poll {
    pub send: Option<(AwaySettings, Push)>,
    pub again: Option<Duration>,
}

pub struct AwayWatch {
    settings: AwaySettings,
    gate: AwayGate,
    scheduled: Option<Instant>,
}

impl AwayWatch {
    pub fn new(home: &Path) -> AwayWatch {
        AwayWatch {
            settings: AwaySettings::load(home),
            gate: AwayGate::default(),
            scheduled: None,
        }
    }

    pub fn reload(&mut self, home: &Path) {
        self.settings = AwaySettings::load(home);
        if !self.settings.enabled {
            self.gate.clear();
        }
    }

    pub fn entered(&mut self, alerts: &[Alert]) {
        if self.settings.enabled {
            self.gate.add(
                alerts
                    .iter()
                    .filter(|alert| {
                        alert.state.needs_input() || alert.state == SessionState::Stalled
                    })
                    .cloned(),
            );
        }
    }

    pub fn poll(&mut self, snapshot: Option<&Snapshot>, now: Instant) -> Poll {
        self.poll_with(snapshot, now, |settings| {
            settings.is_away(platform::idle_for(), platform::screen_locked())
        })
    }

    fn poll_with(
        &mut self,
        snapshot: Option<&Snapshot>,
        now: Instant,
        is_away: impl FnOnce(&AwaySettings) -> bool,
    ) -> Poll {
        self.gate.keep_only(|alert| {
            snapshot.is_some_and(|snapshot| {
                snapshot.sessions.iter().any(|session| {
                    session.session_id == alert.session_id
                        && session.alerting
                        && session.state == alert.state
                })
            })
        });
        let send = if self.gate.is_waiting() {
            self.gate
                .due(is_away(&self.settings), now)
                .map(|alerts| (self.settings.clone(), Push::of(&alerts)))
        } else {
            None
        };
        let again =
            (self.gate.is_waiting() && self.scheduled.is_none_or(|at| at <= now)).then_some(POLL);
        if again.is_some() {
            self.scheduled = Some(now + POLL);
        }
        Poll { send, again }
    }
}

#[tauri::command]
pub fn get_away(feed: State<'_, Arc<Feed>>) -> AwayView {
    AwaySettings::load(&feed.home).view()
}

#[tauri::command]
pub fn set_away(
    app: AppHandle,
    feed: State<'_, Arc<Feed>>,
    change: AwayChange,
) -> Result<AwayView, String> {
    let next = AwaySettings::load(&feed.home).changed(change)?;
    next.save(&feed.home)
        .map_err(|error| format!("cannot save the away alerts: {error}"))?;
    shell::post(&app, Action::AwayChanged);
    Ok(next.view())
}

#[tauri::command]
pub async fn test_away(feed: State<'_, Arc<Feed>>) -> Result<(), String> {
    let settings = AwaySettings::load(&feed.home);
    if settings.url.is_empty() {
        return Err("Enter the URL to send alerts to first".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || send(&settings, &Push::test()))
        .await
        .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::{session, snapshot};

    fn alert(id: &str, state: SessionState) -> Alert {
        Alert {
            session_id: id.to_string(),
            project: Some(format!("project-{id}")),
            name: format!("title {id}"),
            state,
            activity: Some("Running npm test".to_string()),
            decision: None,
            request: None,
        }
    }

    fn enabled() -> AwaySettings {
        AwaySettings {
            enabled: true,
            url: "https://ntfy.sh/my-beacon".to_string(),
            token: "tk_secret".to_string(),
            ..AwaySettings::default()
        }
    }

    fn watch(settings: AwaySettings) -> AwayWatch {
        AwayWatch {
            settings,
            gate: AwayGate::default(),
            scheduled: None,
        }
    }

    #[test]
    fn away_means_idle_for_the_threshold_or_a_locked_screen() {
        let settings = AwaySettings::default();
        assert!(!settings.is_away(Duration::from_secs(299), false));
        assert!(settings.is_away(Duration::from_secs(300), false));
        assert!(settings.is_away(Duration::ZERO, true));
        let strict = AwaySettings {
            idle_minutes: 30,
            ..settings
        };
        assert!(!strict.is_away(Duration::from_secs(600), false));
    }

    #[test]
    fn a_push_waits_for_the_coalescing_window_and_leaves_as_one() {
        let start = Instant::now();
        let mut gate = AwayGate::default();
        gate.add([alert("a", SessionState::NeedsPermission)]);
        assert_eq!(gate.due(true, start), None);
        gate.add([alert("b", SessionState::NeedsAnswer)]);
        assert_eq!(gate.due(true, start + Duration::from_secs(4)), None);
        let sent = gate.due(true, start + Duration::from_secs(5)).unwrap();
        assert_eq!(sent.len(), 2);
        assert_eq!(gate.due(true, start + Duration::from_secs(60)), None);
    }

    #[test]
    fn presence_resets_the_coalescing_window() {
        let start = Instant::now();
        let mut gate = AwayGate::default();
        gate.add([alert("a", SessionState::NeedsPermission)]);
        assert_eq!(gate.due(true, start), None);
        assert_eq!(gate.due(false, start + Duration::from_secs(4)), None);
        assert_eq!(gate.due(true, start + Duration::from_secs(6)), None);
        assert!(gate.due(true, start + Duration::from_secs(11)).is_some());
    }

    #[test]
    fn pushes_are_at_least_thirty_seconds_apart_and_the_next_one_keeps_what_piled_up() {
        let start = Instant::now();
        let mut gate = AwayGate::default();
        gate.add([alert("a", SessionState::NeedsPermission)]);
        gate.due(true, start);
        assert!(gate.due(true, start + COALESCE).is_some());
        gate.add([alert("b", SessionState::NeedsAnswer)]);
        let second = start + COALESCE + Duration::from_secs(10);
        assert_eq!(gate.due(true, second), None);
        assert_eq!(gate.due(true, second + COALESCE), None);
        let sent = gate.due(true, start + COALESCE + MIN_GAP).unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].session_id, "b");
    }

    #[test]
    fn a_session_that_needs_you_twice_is_listed_once() {
        let start = Instant::now();
        let mut gate = AwayGate::default();
        gate.add([alert("a", SessionState::NeedsPermission)]);
        gate.add([alert("a", SessionState::NeedsAnswer)]);
        assert_eq!(gate.due(true, start), None);
        let sent = gate.due(true, start + COALESCE).unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].state, SessionState::NeedsAnswer);
    }

    #[test]
    fn only_states_that_need_the_user_are_queued_and_only_when_enabled() {
        let mut off = watch(AwaySettings::default());
        off.entered(&[alert("a", SessionState::NeedsPermission)]);
        assert!(!off.gate.is_waiting());
        let mut on = watch(enabled());
        on.entered(&[
            alert("done", SessionState::Done),
            alert("error", SessionState::Error),
        ]);
        assert!(!on.gate.is_waiting());
        on.entered(&[
            alert("a", SessionState::NeedsPermission),
            alert("b", SessionState::NeedsAnswer),
            alert("c", SessionState::NeedsPlanApproval),
            alert("d", SessionState::NeedsMcpInput),
            alert("e", SessionState::Stalled),
        ]);
        assert_eq!(on.gate.waiting.len(), 5);
    }

    #[test]
    fn a_session_answered_while_the_user_was_present_never_pushes() {
        let mut watch = watch(enabled());
        watch.entered(&[alert("a", SessionState::NeedsPermission)]);
        let start = Instant::now();
        let present = |_: &AwaySettings| false;
        let waiting = snapshot(vec![session("a", SessionState::NeedsPermission)]);
        let poll = watch.poll_with(Some(&waiting), start, present);
        assert!(poll.send.is_none());
        assert_eq!(poll.again, Some(POLL));
        let answered = snapshot(vec![session("a", SessionState::Working)]);
        let poll = watch.poll_with(Some(&answered), start + POLL, |_| true);
        assert!(poll.send.is_none());
        assert_eq!(poll.again, None);
    }

    #[test]
    fn leaving_while_a_session_waits_sends_a_push_once() {
        let mut watch = watch(enabled());
        watch.entered(&[alert("a", SessionState::NeedsPermission)]);
        let start = Instant::now();
        let waiting = snapshot(vec![session("a", SessionState::NeedsPermission)]);
        assert!(
            watch
                .poll_with(Some(&waiting), start, |_| false)
                .send
                .is_none()
        );
        assert!(
            watch
                .poll_with(Some(&waiting), start + POLL, |_| true)
                .send
                .is_none()
        );
        let poll = watch.poll_with(Some(&waiting), start + POLL * 2, |_| true);
        let (settings, push) = poll.send.unwrap();
        assert_eq!(settings.url, "https://ntfy.sh/my-beacon");
        assert_eq!(push.title, "project-a needs permission");
        assert_eq!(poll.again, None);
        assert!(
            watch
                .poll_with(Some(&waiting), start + POLL * 3, |_| true)
                .send
                .is_none()
        );
    }

    #[test]
    fn polls_are_scheduled_once_not_once_per_snapshot() {
        let mut watch = watch(enabled());
        watch.entered(&[alert("a", SessionState::NeedsPermission)]);
        let start = Instant::now();
        let waiting = snapshot(vec![session("a", SessionState::NeedsPermission)]);
        assert_eq!(
            watch.poll_with(Some(&waiting), start, |_| false).again,
            Some(POLL)
        );
        assert_eq!(
            watch
                .poll_with(Some(&waiting), start + Duration::from_secs(1), |_| false)
                .again,
            None
        );
        assert_eq!(
            watch
                .poll_with(Some(&waiting), start + POLL, |_| false)
                .again,
            Some(POLL)
        );
    }

    #[test]
    fn a_single_push_names_the_project_the_session_and_what_it_needs() {
        let mut one = alert("a", SessionState::NeedsPermission);
        one.request = Some("Bash: npm test".to_string());
        let push = Push::of(&[one]);
        assert_eq!(push.title, "project-a needs permission");
        assert_eq!(push.message, "title a\nBash: npm test");
        let several = Push::of(&[
            alert("a", SessionState::NeedsPermission),
            alert("b", SessionState::Stalled),
        ]);
        assert_eq!(several.title, "2 sessions need you");
        assert_eq!(
            several.message,
            "project-a / title a needs permission\nproject-b / title b may be stalled"
        );
    }

    #[test]
    fn ntfy_gets_the_topic_in_a_json_body_and_a_webhook_gets_the_sessions() {
        let push = Push::of(&[alert("a", SessionState::NeedsAnswer)]);
        let ntfy = push.body(&enabled()).unwrap();
        assert_eq!(ntfy["topic"], "my-beacon");
        assert_eq!(ntfy["title"], "project-a has a question");
        let hook = AwaySettings {
            service: Service::Webhook,
            url: "https://example.test/hook".to_string(),
            ..enabled()
        };
        let body = push.body(&hook).unwrap();
        assert_eq!(body["event"], "needs_you");
        assert_eq!(body["sessions"][0]["session_id"], "a");
        assert_eq!(body["sessions"][0]["needs"], "has a question");
    }

    #[test]
    fn the_curl_config_keeps_the_token_and_the_body_off_the_command_line_and_escapes_them() {
        let mut one = alert("a", SessionState::NeedsPermission);
        one.name = "say \"hi\"\\now".to_string();
        let config = curl_config(&enabled(), &Push::of(&[one])).unwrap();
        assert!(config.contains("url = \"https://ntfy.sh/\""), "{config}");
        assert!(config.contains("header = \"Authorization: Bearer tk_secret\""));
        assert!(config.contains("fail"));
        let data = config
            .lines()
            .find(|line| line.starts_with("data-raw = "))
            .unwrap();
        assert!(data.contains(r#"\\\"hi\\\"\\\\now"#), "{data}");
        let tokenless = AwaySettings {
            token: String::new(),
            ..enabled()
        };
        assert!(
            !curl_config(&tokenless, &Push::test())
                .unwrap()
                .contains("Authorization")
        );
    }

    #[test]
    fn curl_errors_never_echo_the_token_or_the_url() {
        let text = without_secrets(
            "curl: (3) bad https://ntfy.sh/my-beacon with tk_secret\n",
            &enabled(),
        );
        assert_eq!(text, "curl: (3) bad *** with ***");
    }

    #[test]
    fn the_ntfy_topic_comes_from_the_last_path_segment() {
        assert_eq!(
            ntfy_target("https://ntfy.sh/my-beacon"),
            Some(("https://ntfy.sh/".to_string(), "my-beacon".to_string()))
        );
        assert_eq!(
            ntfy_target("https://ntfy.example.com:8443/alerts/"),
            Some((
                "https://ntfy.example.com:8443/".to_string(),
                "alerts".to_string()
            ))
        );
        assert_eq!(ntfy_target("https://ntfy.sh"), None);
        assert_eq!(ntfy_target("https://ntfy.sh/"), None);
    }

    #[test]
    fn a_change_validates_the_url_the_service_and_the_idle_choice() {
        let base = AwaySettings::default();
        let change = |url: &str| AwayChange {
            url: Some(url.to_string()),
            ..AwayChange::default()
        };
        assert!(base.changed(change("ftp://x/y")).is_err());
        assert!(base.changed(change("https://ntfy.sh")).is_err());
        assert!(base.changed(change("https://ntfy.sh/topic")).is_ok());
        assert!(
            base.changed(AwayChange {
                enabled: Some(true),
                ..AwayChange::default()
            })
            .is_err()
        );
        assert!(
            base.changed(AwayChange {
                idle_minutes: Some(7),
                ..AwayChange::default()
            })
            .is_err()
        );
        let webhook = base
            .changed(AwayChange {
                service: Some(Service::Webhook),
                url: Some("https://example.test/hook".to_string()),
                token: Some("  secret ".to_string()),
                ..AwayChange::default()
            })
            .unwrap();
        assert_eq!(webhook.token, "secret");
        assert!(webhook.view().has_token);
    }

    #[test]
    fn settings_round_trip_through_the_home_and_the_view_hides_the_token() {
        let home = std::env::temp_dir().join(format!("beacon-away-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        assert!(!AwaySettings::load(&home).enabled);
        enabled().save(&home).unwrap();
        let loaded = AwaySettings::load(&home);
        assert!(loaded == enabled());
        let view = serde_json::to_string(&loaded.view()).unwrap();
        assert!(!view.contains("tk_secret"), "{view}");
        std::fs::remove_dir_all(&home).unwrap();
    }
}
