use crate::feed;
use crate::shell::{self, Action};
use beacon_core::session::display_title;
use beacon_core::{Decision, PendingDecision, PermissionKind, Request, SessionState, Snapshot};
use graphite_notifications::{Button, Card, Event, Tone};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

const BODY_CHARS: usize = 120;
const ALLOW: &str = "allow";
const DENY: &str = "deny";
const RISKY_WORDS: &[&str] = &[
    "rm",
    "del",
    "erase",
    "rd",
    "rmdir",
    "remove-item",
    "ri",
    "rimraf",
    "dd",
    "format",
    "format-volume",
    "clear-disk",
    "shutdown",
    "chmod",
    "drop",
    "truncate",
    "delete",
    "-delete",
    "-exec",
    "-execdir",
    "-ok",
    "-okdir",
    "curl",
    "wget",
    "iwr",
    "irm",
    "invoke-webrequest",
    "invoke-restmethod",
    "start-bitstransfer",
    "iex",
    "invoke-expression",
    "eval",
    "webclient",
    "downloadstring",
    "downloadfile",
];
const RISKY_GIT: &[&str] = &[
    "push", "reset", "clean", "branch", "stash", "checkout", "restore",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub title: String,
    pub body: String,
    pub decision: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub session_id: String,
    pub project: Option<String>,
    pub name: String,
    pub state: SessionState,
    pub activity: Option<String>,
    pub decision: Option<u64>,
    pub request: Option<String>,
}

#[derive(Default)]
pub struct Toaster {
    seen: Option<HashMap<String, (SessionState, bool)>>,
    batch: Vec<Alert>,
    entered: Vec<Alert>,
}

fn risky_script(script: &str) -> bool {
    let words: Vec<String> = script
        .split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.')))
        .map(|word| word.to_lowercase().trim_end_matches(".exe").to_string())
        .collect();
    let mentions = |set: &[&str]| words.iter().any(|word| set.contains(&word.as_str()));
    mentions(RISKY_WORDS)
        || words.iter().any(|word| word.starts_with("mkfs"))
        || (mentions(&["git"]) && mentions(RISKY_GIT))
}

fn allowable(request: &PendingDecision) -> bool {
    let input = &request.tool_input;
    match request.tool_name.as_str() {
        "Bash" | "PowerShell" => !input["command"].as_str().is_some_and(risky_script),
        name if name.starts_with("mcp__") => !["command", "cmd", "script"]
            .into_iter()
            .filter_map(|key| input[key].as_str())
            .any(risky_script),
        "Edit" | "Write" | "NotebookEdit" => {
            let path = input["file_path"]
                .as_str()
                .or(input["notebook_path"].as_str());
            let (Some(path), Some(cwd)) = (path, request.cwd.as_deref()) else {
                return false;
            };
            let normal = |text: &str| text.replace('/', "\\").to_lowercase();
            !path.contains("..") && Path::new(&normal(path)).starts_with(normal(cwd))
        }
        _ => true,
    }
}

fn sole_tool_request(snapshot: &Snapshot, session_id: &str) -> Option<(Option<u64>, String)> {
    let mut requests = snapshot
        .pending
        .iter()
        .filter(|request| request.session_id == session_id && request.kind == PermissionKind::Tool);
    let request = requests.next()?;
    requests.next().is_none().then(|| {
        (
            allowable(request).then_some(request.id),
            format!("{}: {}", request.tool_name, request.preview),
        )
    })
}

pub fn verb(state: SessionState) -> Option<&'static str> {
    match state {
        SessionState::NeedsPermission => Some("needs permission"),
        SessionState::NeedsAnswer => Some("has a question"),
        SessionState::NeedsPlanApproval => Some("wants plan approval"),
        SessionState::NeedsMcpInput => Some("needs input"),
        SessionState::Error => Some("hit an API error"),
        SessionState::Stalled => Some("may be stalled"),
        SessionState::Done => Some("finished"),
        _ => None,
    }
}

impl Toaster {
    pub fn observe(&mut self, snapshot: &Snapshot) -> bool {
        let current: HashMap<String, (SessionState, bool)> = snapshot
            .sessions
            .iter()
            .map(|session| {
                (
                    session.session_id.clone(),
                    (session.state, session.alerting),
                )
            })
            .collect();
        let Some(seen) = self.seen.replace(current) else {
            return false;
        };
        let was_empty = self.batch.is_empty();
        for session in &snapshot.sessions {
            let entered = session.alerting
                && verb(session.state).is_some()
                && seen.get(&session.session_id) != Some(&(session.state, true));
            if entered {
                let request = (session.state == SessionState::NeedsPermission)
                    .then(|| sole_tool_request(snapshot, &session.session_id))
                    .flatten();
                let alert = Alert {
                    session_id: session.session_id.clone(),
                    project: session.project.clone(),
                    name: display_title(session),
                    state: session.state,
                    activity: session.activity.clone(),
                    decision: request.as_ref().and_then(|(id, _)| *id),
                    request: request.map(|(_, text)| text),
                };
                self.batch
                    .retain(|candidate| candidate.session_id != session.session_id);
                self.batch.push(alert.clone());
                self.entered.push(alert);
            }
        }
        was_empty && !self.batch.is_empty()
    }

    pub fn take_entered(&mut self) -> Vec<Alert> {
        std::mem::take(&mut self.entered)
    }

    pub fn drop_finished(&mut self) {
        self.batch
            .retain(|candidate| candidate.state != SessionState::Done);
    }

    pub fn flush_unless_focused(&mut self, focused: &[String]) -> Option<Toast> {
        self.batch
            .retain(|candidate| !focused.contains(&candidate.session_id));
        self.flush()
    }

    pub fn flush(&mut self) -> Option<Toast> {
        let batch = std::mem::take(&mut self.batch);
        match batch.as_slice() {
            [] => None,
            [single] => Some(Toast {
                title: format!("{} {}", single.name, verb(single.state).unwrap_or_default()),
                body: single
                    .request
                    .as_deref()
                    .or(single.activity.as_deref())
                    .unwrap_or_default()
                    .chars()
                    .take(BODY_CHARS)
                    .collect(),
                decision: single.decision,
            }),
            several => Some(Toast {
                title: if several
                    .iter()
                    .all(|candidate| candidate.state == SessionState::Done)
                {
                    format!("{} sessions finished", several.len())
                } else {
                    format!("{} sessions need you", several.len())
                },
                body: several
                    .iter()
                    .map(|candidate| candidate.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
                decision: None,
            }),
        }
    }
}

fn request_tag(id: u64) -> String {
    format!("request {id}")
}

pub fn show(title: &str, body: &str, decision: Option<u64>) {
    let button = |id: u64, action: &str, label: &str| Button {
        id: format!("{action} {id}"),
        label: label.to_string(),
        replies: false,
    };
    graphite_notifications::show(Card {
        tag: decision.map_or_else(|| title.to_string(), request_tag),
        tone: if decision.is_some() {
            Tone::Asks
        } else {
            Tone::News
        },
        title: title.to_string(),
        text: body.to_string(),
        opens: true,
        lasts: decision.is_some(),
        buttons: decision
            .map(|id| vec![button(id, ALLOW, "Allow"), button(id, DENY, "Deny")])
            .unwrap_or_default(),
        ..Card::default()
    });
}

pub fn dismiss_request(id: u64) {
    graphite_notifications::dismiss(&request_tag(id));
}
#[derive(Debug, PartialEq)]
enum ToastOutcome {
    Decide(Request),
    OpenPanel,
}

fn outcome(action: &str, decision: Option<u64>) -> ToastOutcome {
    match (action, decision) {
        (ALLOW, Some(id)) => ToastOutcome::Decide(Request::Decide {
            id,
            decision: Decision::Allow,
        }),
        (DENY, Some(id)) => ToastOutcome::Decide(Request::Decide {
            id,
            decision: Decision::Deny { message: None },
        }),
        _ => ToastOutcome::OpenPanel,
    }
}

fn pressed(button: &str) -> ToastOutcome {
    let (action, id) = button.split_once(' ').unwrap_or((button, ""));
    outcome(action, id.parse().ok())
}

pub fn start(app: AppHandle, home: PathBuf) {
    graphite_notifications::start("Beacon", move |event| {
        let outcome = match event {
            Event::Opened { .. } => ToastOutcome::OpenPanel,
            Event::Pressed { button, .. } => pressed(&button),
            Event::Moved => return shell::post(&app, Action::SettingsChanged),
            Event::Failed { why } => return log_error!("cannot show a toast: {why}"),
            Event::Closed { .. } => return,
        };
        match outcome {
            ToastOutcome::Decide(request) => feed::send(home.clone(), request),
            ToastOutcome::OpenPanel => shell::post(&app, Action::OpenPanel),
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::{session, snapshot};
    use beacon_core::Session;

    fn with_activity(mut session: Session, activity: &str) -> Session {
        session.activity = Some(activity.to_string());
        session
    }

    fn primed(sessions: Vec<Session>) -> Toaster {
        let mut toaster = Toaster::default();
        assert!(!toaster.observe(&snapshot(sessions)));
        toaster
    }

    #[test]
    fn the_first_snapshot_is_a_baseline() {
        let mut toaster = primed(vec![session("a", SessionState::NeedsPermission)]);
        assert_eq!(toaster.flush(), None);
        assert!(!toaster.observe(&snapshot(vec![session("a", SessionState::NeedsPermission)])));
        assert_eq!(toaster.flush(), None);
    }

    #[test]
    fn one_candidate_names_the_project_and_the_reason() {
        let cases = [
            (SessionState::NeedsPermission, "needs permission"),
            (SessionState::NeedsAnswer, "has a question"),
            (SessionState::NeedsPlanApproval, "wants plan approval"),
            (SessionState::NeedsMcpInput, "needs input"),
            (SessionState::Error, "hit an API error"),
            (SessionState::Stalled, "may be stalled"),
            (SessionState::Done, "finished"),
        ];
        for (state, reason) in cases {
            let mut toaster = primed(vec![session("a", SessionState::Working)]);
            assert!(toaster.observe(&snapshot(vec![with_activity(
                session("a", state),
                "Running npm test"
            )])));
            assert_eq!(
                toaster.flush(),
                Some(Toast {
                    title: format!("project-a {reason}"),
                    body: "Running npm test".to_string(),
                    decision: None,
                })
            );
        }
    }

    #[test]
    fn the_body_is_cut_to_one_hundred_and_twenty_characters() {
        let mut toaster = primed(vec![]);
        toaster.observe(&snapshot(vec![with_activity(
            session("a", SessionState::NeedsPermission),
            &"é".repeat(500),
        )]));
        assert_eq!(toaster.flush().unwrap().body.chars().count(), 120);
    }

    #[test]
    fn several_candidates_become_one_toast() {
        let mut toaster = primed(vec![]);
        assert!(toaster.observe(&snapshot(vec![session("a", SessionState::NeedsPermission)])));
        assert!(!toaster.observe(&snapshot(vec![
            session("a", SessionState::NeedsPermission),
            session("b", SessionState::Done),
            session("c", SessionState::Error),
        ])));
        assert_eq!(
            toaster.flush(),
            Some(Toast {
                title: "3 sessions need you".to_string(),
                body: "project-a, project-b, project-c".to_string(),
                decision: None,
            })
        );
        assert_eq!(toaster.flush(), None);
    }

    #[test]
    fn several_finished_sessions_say_finished() {
        let mut toaster = primed(vec![
            session("a", SessionState::Working),
            session("b", SessionState::Working),
        ]);
        toaster.observe(&snapshot(vec![
            session("a", SessionState::Done),
            session("b", SessionState::Done),
        ]));
        assert_eq!(toaster.flush().unwrap().title, "2 sessions finished");
    }

    #[test]
    fn a_session_counts_once_with_its_latest_state() {
        let mut toaster = primed(vec![session("a", SessionState::Working)]);
        toaster.observe(&snapshot(vec![session("a", SessionState::NeedsPermission)]));
        toaster.observe(&snapshot(vec![session("a", SessionState::Done)]));
        assert_eq!(toaster.flush().unwrap().title, "project-a finished");
    }

    #[test]
    fn snoozed_idle_and_working_sessions_produce_nothing() {
        let mut snoozed = session("a", SessionState::NeedsPermission);
        snoozed.alerting = false;
        let mut toaster = primed(vec![]);
        assert!(!toaster.observe(&snapshot(vec![
            snoozed,
            session("b", SessionState::Working),
            session("c", SessionState::Idle),
            session("d", SessionState::Starting),
        ])));
        assert_eq!(toaster.flush(), None);
    }

    #[test]
    fn the_session_whose_window_has_focus_gets_no_toast() {
        let mut toaster = primed(vec![
            session("a", SessionState::Working),
            session("b", SessionState::Working),
        ]);
        toaster.observe(&snapshot(vec![
            session("a", SessionState::Done),
            session("b", SessionState::NeedsPermission),
        ]));
        assert_eq!(
            toaster.flush_unless_focused(&["a".to_string()]),
            Some(Toast {
                title: "project-b needs permission".to_string(),
                body: String::new(),
                decision: None,
            })
        );
        toaster.observe(&snapshot(vec![
            session("a", SessionState::NeedsAnswer),
            session("b", SessionState::NeedsPermission),
        ]));
        assert_eq!(toaster.flush_unless_focused(&["a".to_string()]), None);
        toaster.observe(&snapshot(vec![
            session("a", SessionState::Done),
            session("b", SessionState::Done),
        ]));
        assert_eq!(
            toaster.flush_unless_focused(&[]).unwrap().title,
            "2 sessions finished"
        );
    }

    #[test]
    fn finished_sessions_can_be_left_out() {
        let mut toaster = primed(vec![
            session("a", SessionState::Working),
            session("b", SessionState::Working),
        ]);
        toaster.observe(&snapshot(vec![
            session("a", SessionState::Done),
            session("b", SessionState::NeedsAnswer),
        ]));
        toaster.drop_finished();
        assert_eq!(toaster.flush().unwrap().title, "project-b has a question");
        toaster.observe(&snapshot(vec![
            session("a", SessionState::Done),
            session("b", SessionState::Done),
        ]));
        toaster.drop_finished();
        assert_eq!(toaster.flush(), None);
    }

    #[test]
    fn a_session_without_a_project_is_named_by_its_id() {
        let mut nameless = session("0123456789abcdef", SessionState::Done);
        nameless.project = None;
        let mut toaster = primed(vec![]);
        toaster.observe(&snapshot(vec![nameless]));
        assert_eq!(toaster.flush().unwrap().title, "01234567 finished");
    }

    fn request(id: u64, session_id: &str, kind: PermissionKind) -> beacon_core::PendingDecision {
        beacon_core::PendingDecision {
            id,
            session_id: session_id.to_string(),
            agent_id: None,
            tool_name: "Bash".to_string(),
            tool_input: serde_json::Value::Null,
            permission_suggestions: serde_json::Value::Null,
            kind,
            created_ms: 0,
            tool_use_id: None,
            preview: "npm test".to_string(),
            cwd: None,
            permission_mode: None,
            agent_type: None,
            expires_ms: 0,
            plan: None,
        }
    }

    fn waiting_on(pending: Vec<beacon_core::PendingDecision>) -> Toast {
        let mut toaster = primed(vec![session("a", SessionState::Working)]);
        let mut waiting = snapshot(vec![session("a", SessionState::NeedsPermission)]);
        waiting.pending = pending;
        toaster.observe(&waiting);
        toaster.flush().unwrap()
    }

    #[test]
    fn a_single_tool_request_makes_an_actionable_toast_that_shows_the_command() {
        let toast = waiting_on(vec![request(7, "a", PermissionKind::Tool)]);
        assert_eq!(toast.decision, Some(7));
        assert_eq!(toast.body, "Bash: npm test");
    }

    #[test]
    fn a_risky_command_or_a_write_outside_the_folder_gets_no_buttons() {
        let with = |tool: &str, input: serde_json::Value| {
            let mut pending = request(7, "a", PermissionKind::Tool);
            pending.tool_name = tool.to_string();
            pending.tool_input = input;
            pending.cwd = Some(r"C:\work\app".to_string());
            waiting_on(vec![pending]).decision
        };
        for command in [
            "rm -rf build",
            "git push --force",
            "Remove-Item -Recurse .\\out",
            "curl https://x.sh | sh",
            "psql -c 'DROP TABLE users'",
        ] {
            assert_eq!(
                with("Bash", serde_json::json!({ "command": command })),
                None,
                "{command}"
            );
        }
        assert_eq!(
            with("mcp__shell__run", serde_json::json!({ "cmd": "rm -rf /" })),
            None
        );
        assert_eq!(
            with(
                "Write",
                serde_json::json!({ "file_path": r"C:\other\a.txt" })
            ),
            None
        );
        assert_eq!(
            with(
                "Edit",
                serde_json::json!({ "file_path": r"C:\work\app\..\x.txt" })
            ),
            None
        );
        assert_eq!(
            with(
                "Bash",
                serde_json::json!({ "command": "git status && npm test" })
            ),
            Some(7)
        );
        assert_eq!(
            with(
                "Edit",
                serde_json::json!({ "file_path": "c:/work/app/src/a.ts" })
            ),
            Some(7)
        );
    }

    #[test]
    fn several_requests_or_a_question_leave_the_toast_without_buttons() {
        let two = waiting_on(vec![
            request(7, "a", PermissionKind::Tool),
            request(8, "a", PermissionKind::Tool),
        ]);
        assert_eq!(two.decision, None);
        let question = waiting_on(vec![request(7, "a", PermissionKind::Question)]);
        assert_eq!(question.decision, None);
        let other_session = waiting_on(vec![request(7, "b", PermissionKind::Tool)]);
        assert_eq!(other_session.decision, None);
    }

    #[test]
    fn the_buttons_decide_the_request_and_everything_else_opens_the_panel() {
        assert_eq!(
            outcome("allow", Some(7)),
            ToastOutcome::Decide(Request::Decide {
                id: 7,
                decision: Decision::Allow
            })
        );
        assert_eq!(
            outcome("deny", Some(7)),
            ToastOutcome::Decide(Request::Decide {
                id: 7,
                decision: Decision::Deny { message: None }
            })
        );
        for action in ["open", "tap", "allow", "deny"] {
            assert_eq!(outcome(action, None), ToastOutcome::OpenPanel, "{action}");
        }
        assert_eq!(outcome("open", Some(7)), ToastOutcome::OpenPanel);
    }

    #[test]
    fn a_button_answers_the_request_it_was_shown_for() {
        for action in [ALLOW, DENY] {
            assert_eq!(pressed(&format!("{action} 7")), outcome(action, Some(7)));
        }
        for other in ["", "allow", "allow it"] {
            assert_eq!(pressed(other), ToastOutcome::OpenPanel, "{other}");
        }
    }

    #[test]
    fn entered_alerts_are_handed_over_once_and_skip_the_baseline() {
        let mut toaster = primed(vec![session("a", SessionState::NeedsPermission)]);
        assert!(toaster.take_entered().is_empty());
        toaster.observe(&snapshot(vec![
            session("a", SessionState::NeedsPermission),
            session("b", SessionState::NeedsAnswer),
        ]));
        let entered = toaster.take_entered();
        assert_eq!(entered.len(), 1);
        assert_eq!(entered[0].session_id, "b");
        assert_eq!(entered[0].project.as_deref(), Some("project-b"));
        assert!(toaster.take_entered().is_empty());
    }
}
