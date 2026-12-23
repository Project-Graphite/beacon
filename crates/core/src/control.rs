use crate::account::AccountUsage;
use crate::config::LiveConfig;
use crate::history::HistoryEntry;
use crate::platform;
use crate::progress::{Step, Task};
use crate::prompts::PromptPath;
use crate::session::Session;
use crate::state::PermissionKind;
use beacon_protocol::{Channel, ENDPOINT_FILE, Endpoint, VERSION, encode_preamble};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Snapshot,
    Subscribe,
    Ended,
    History {
        limit: usize,
    },
    Notify {
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    Reconcile,
    Decide {
        id: u64,
        decision: Decision,
    },
    Acknowledge {
        session_id: String,
    },
    AcknowledgeFinished,
    Dismiss {
        session_id: String,
    },
    Undismiss {
        session_id: String,
    },
    Snooze {
        session_id: Option<String>,
        minutes: u64,
    },
    Unsnooze {
        session_id: Option<String>,
    },
    Detail {
        session_id: String,
    },
    QueuePrompt {
        session_id: String,
        text: String,
    },
    CancelPrompt {
        id: u64,
    },
    RefreshUsage,
    SetConfig {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stall_minutes: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer_unattended: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        clear_finished_minutes: Option<u64>,
    },
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Decision {
    Allow,
    AllowWithInput {
        input: Value,
    },
    AllowAlways {
        permissions: Vec<Value>,
    },
    Answer {
        answers: Map<String, Value>,
    },
    Deny {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    DenyAndStop {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<SessionDetail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_path: Option<PromptPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<Vec<Session>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history: Option<Vec<HistoryEntry>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub id: u64,
    pub title: Option<String>,
    pub message: String,
}

impl Reply {
    pub fn ok() -> Reply {
        Reply {
            ok: true,
            error: None,
            snapshot: None,
            detail: None,
            prompt_path: None,
            ended: None,
            history: None,
            notices: Vec::new(),
        }
    }

    pub fn failed(error: impl Into<String>) -> Reply {
        Reply {
            ok: false,
            error: Some(error.into()),
            ..Reply::ok()
        }
    }

    pub fn with_snapshot(snapshot: Snapshot) -> Reply {
        Reply {
            snapshot: Some(snapshot),
            ..Reply::ok()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub sessions: Vec<Session>,
    #[serde(default)]
    pub ended_count: usize,
    pub pending: Vec<PendingDecision>,
    pub resolved: Vec<ResolvedDecision>,
    pub snoozed_until_ms: Option<u64>,
    pub account_usage: Option<AccountUsage>,
    pub config: LiveConfig,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionDetail {
    pub session_id: String,
    pub timeline: Vec<TimelineEntry>,
    pub last_message: Option<String>,
    #[serde(default)]
    pub steps: Vec<Step>,
    #[serde(default)]
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimelineEntry {
    pub t_ms: u64,
    pub event: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingDecision {
    pub id: u64,
    pub session_id: String,
    pub agent_id: Option<String>,
    pub tool_name: String,
    pub tool_input: Value,
    pub permission_suggestions: Value,
    pub kind: PermissionKind,
    pub created_ms: u64,
    pub tool_use_id: Option<String>,
    #[serde(default)]
    pub preview: String,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default)]
    pub permission_mode: Option<String>,
    #[serde(default)]
    pub agent_type: Option<String>,
    #[serde(default)]
    pub expires_ms: u64,
    #[serde(default)]
    pub plan: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resolution {
    Decided,
    AllowedInSession,
    DeniedInSession,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedDecision {
    pub id: u64,
    pub session_id: String,
    pub tool_name: String,
    pub resolution: Resolution,
    pub resolved_ms: u64,
}

pub struct ControlClient {
    pipe: BufReader<File>,
}

impl ControlClient {
    pub fn connect(home: &Path) -> io::Result<ControlClient> {
        let written = std::fs::read_to_string(home.join(ENDPOINT_FILE)).unwrap_or_default();
        let endpoint = Endpoint::parse(&written).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("no usable endpoint file in {}", home.display()),
            )
        })?;
        if Endpoint::version_in(&written) > VERSION {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the running Beacon is newer than this program understands; update this program",
            ));
        }
        let mut pipe = platform::open_pipe(&endpoint.pipe_name, Duration::from_secs(2))?;
        pipe.write_all(&encode_preamble(Channel::Control, &endpoint.token)?)?;
        Ok(ControlClient {
            pipe: BufReader::new(pipe),
        })
    }

    pub fn request(&mut self, request: &Request) -> io::Result<Reply> {
        let mut line = serde_json::to_vec(request)?;
        line.push(b'\n');
        self.pipe.get_mut().write_all(&line)?;
        self.read_reply()
    }

    pub fn subscribe(mut self) -> io::Result<Subscription> {
        let first = self.request(&Request::Subscribe)?;
        Ok(Subscription {
            client: self,
            first: Some(first),
        })
    }

    fn read_reply(&mut self) -> io::Result<Reply> {
        let mut line = String::new();
        if self.pipe.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "the core closed the control connection",
            ));
        }
        Ok(serde_json::from_str(&line)?)
    }
}

pub struct Subscription {
    client: ControlClient,
    first: Option<Reply>,
}

impl Iterator for Subscription {
    type Item = io::Result<Reply>;

    fn next(&mut self) -> Option<io::Result<Reply>> {
        match self.first.take() {
            Some(first) => Some(Ok(first)),
            None => match self.client.read_reply() {
                Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => None,
                other => Some(other),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::progress::StepKind;
    use crate::session::Provider;

    #[test]
    fn requests_have_the_documented_shapes() {
        let decide = Request::Decide {
            id: 3,
            decision: Decision::Deny {
                message: Some("no".to_string()),
            },
        };
        assert_eq!(
            serde_json::to_string(&decide).unwrap(),
            r#"{"op":"decide","id":3,"decision":{"type":"deny","message":"no"}}"#
        );
        let parsed: Request =
            serde_json::from_str(r#"{"op":"decide","id":1,"decision":{"type":"deny"}}"#).unwrap();
        assert_eq!(
            parsed,
            Request::Decide {
                id: 1,
                decision: Decision::Deny { message: None }
            }
        );
        assert_eq!(
            serde_json::to_string(&Request::Snapshot).unwrap(),
            r#"{"op":"snapshot"}"#
        );
        assert_eq!(
            serde_json::to_string(&Reply::failed("nope")).unwrap(),
            r#"{"ok":false,"error":"nope"}"#
        );
    }

    #[test]
    fn usage_snooze_and_detail_requests_have_the_documented_shapes() {
        let shapes = [
            (
                Request::Snooze {
                    session_id: Some("s".to_string()),
                    minutes: 30,
                },
                r#"{"op":"snooze","session_id":"s","minutes":30}"#,
            ),
            (
                Request::Snooze {
                    session_id: None,
                    minutes: 5,
                },
                r#"{"op":"snooze","session_id":null,"minutes":5}"#,
            ),
            (
                Request::Unsnooze {
                    session_id: Some("s".to_string()),
                },
                r#"{"op":"unsnooze","session_id":"s"}"#,
            ),
            (
                Request::Unsnooze { session_id: None },
                r#"{"op":"unsnooze","session_id":null}"#,
            ),
            (
                Request::Detail {
                    session_id: "s".to_string(),
                },
                r#"{"op":"detail","session_id":"s"}"#,
            ),
            (
                Request::Dismiss {
                    session_id: "s".to_string(),
                },
                r#"{"op":"dismiss","session_id":"s"}"#,
            ),
            (
                Request::Undismiss {
                    session_id: "s".to_string(),
                },
                r#"{"op":"undismiss","session_id":"s"}"#,
            ),
            (Request::RefreshUsage, r#"{"op":"refresh_usage"}"#),
            (
                Request::SetConfig {
                    stall_minutes: Some(15),
                    answer_unattended: None,
                    clear_finished_minutes: None,
                },
                r#"{"op":"set_config","stall_minutes":15}"#,
            ),
            (
                Request::SetConfig {
                    stall_minutes: None,
                    answer_unattended: Some(true),
                    clear_finished_minutes: None,
                },
                r#"{"op":"set_config","answer_unattended":true}"#,
            ),
            (
                Request::SetConfig {
                    stall_minutes: None,
                    answer_unattended: None,
                    clear_finished_minutes: Some(0),
                },
                r#"{"op":"set_config","clear_finished_minutes":0}"#,
            ),
            (
                Request::QueuePrompt {
                    session_id: "s".to_string(),
                    text: "go on".to_string(),
                },
                r#"{"op":"queue_prompt","session_id":"s","text":"go on"}"#,
            ),
            (
                Request::CancelPrompt { id: 4 },
                r#"{"op":"cancel_prompt","id":4}"#,
            ),
            (
                Request::History { limit: 50 },
                r#"{"op":"history","limit":50}"#,
            ),
            (
                Request::Notify {
                    message: "Build done".to_string(),
                    title: Some("CI".to_string()),
                },
                r#"{"op":"notify","message":"Build done","title":"CI"}"#,
            ),
            (
                Request::Notify {
                    message: "Build done".to_string(),
                    title: None,
                },
                r#"{"op":"notify","message":"Build done"}"#,
            ),
        ];
        for (request, json) in shapes {
            assert_eq!(serde_json::to_string(&request).unwrap(), json);
            assert_eq!(serde_json::from_str::<Request>(json).unwrap(), request);
        }
    }

    #[test]
    fn a_newer_core_is_refused_with_a_reason() {
        let home = std::env::temp_dir().join(format!("beacon-newer-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        let written = Endpoint {
            pipe_name: r"\\.\pipe\beacon-newer".to_string(),
            token: "a".repeat(64),
        }
        .to_file_text();
        std::fs::write(
            home.join(ENDPOINT_FILE),
            written.replace(&format!("\n{VERSION}\n"), &format!("\n{}\n", VERSION + 1)),
        )
        .unwrap();
        let refused = ControlClient::connect(&home).err().unwrap();
        assert_eq!(refused.kind(), io::ErrorKind::Unsupported);
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_session_from_an_agent_this_version_does_not_know_is_still_read() {
        let mut session = serde_json::to_value(Session::new("s", 1)).unwrap();
        session["provider"] = "newagent".into();
        session["step_current"] = serde_json::json!({"kind": "dream", "label": "Dreaming"});
        session["something_new"] = true.into();
        let session: Session = serde_json::from_value(session).unwrap();
        assert_eq!(session.provider, Provider::External);
        assert_eq!(session.step_current.unwrap().kind, StepKind::Notice);
    }

    #[test]
    fn the_ended_request_and_a_snapshot_without_an_ended_count_have_their_shapes() {
        assert_eq!(
            serde_json::to_string(&Request::Ended).unwrap(),
            r#"{"op":"ended"}"#
        );
        let snapshot: Snapshot = serde_json::from_str(
            r#"{"sessions":[],"pending":[],"resolved":[],"snoozed_until_ms":null,"account_usage":null,"config":{"stall_minutes":10,"answer_unattended":false}}"#,
        )
        .unwrap();
        assert_eq!(snapshot.ended_count, 0);
    }
}
