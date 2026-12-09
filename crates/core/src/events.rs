use crate::Provider;
use beacon_protocol::external_hook;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;
use std::collections::BTreeMap;

pub const KNOWN_EVENTS: [&str; 33] = [
    "SessionStart",
    "Setup",
    "UserPromptSubmit",
    "UserPromptExpansion",
    "PreToolUse",
    "PermissionRequest",
    "PermissionDenied",
    "PostToolUse",
    "PostToolUseFailure",
    "PostToolBatch",
    "Notification",
    "MessageDisplay",
    "SubagentStart",
    "SubagentStop",
    "TaskCreated",
    "TaskCompleted",
    "Stop",
    "StopFailure",
    "TeammateIdle",
    "InstructionsLoaded",
    "ConfigChange",
    "CwdChanged",
    "DirectoryAdded",
    "FileChanged",
    "WorktreeCreate",
    "WorktreeRemove",
    "PreCompact",
    "PostCompact",
    "PreModelSwitch",
    "PostModelSwitch",
    "Elicitation",
    "ElicitationResult",
    "SessionEnd",
];

#[derive(Debug, Deserialize)]
pub struct Meta {
    pub event: String,
    #[serde(default)]
    pub t_ms: u64,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

impl Meta {
    pub fn env(&self, name: &str) -> Option<&str> {
        self.env.get(name).map(String::as_str)
    }

    pub fn unattended(&self) -> bool {
        self.env("CLAUDE_CODE_SESSION_ATTENDED") == Some("0")
    }
}

#[derive(Debug, Deserialize)]
pub struct Common {
    pub session_id: String,
    pub hook_event_name: String,
    pub transcript_path: Option<String>,
    pub cwd: Option<String>,
    pub permission_mode: Option<String>,
    pub model: Option<String>,
    pub agent_id: Option<String>,
    pub agent_type: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ToolUse {
    pub tool_name: String,
    pub tool_input: Option<Value>,
    pub tool_use_id: Option<String>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct ToolCall {
    pub tool_use_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "hook_event_name")]
pub enum Event {
    SessionStart {
        source: Option<String>,
        model: Option<String>,
        session_title: Option<String>,
    },
    UserPromptSubmit {
        session_title: Option<String>,
        prompt: Option<String>,
    },
    PreToolUse(ToolUse),
    PostToolUse(ToolUse),
    PostToolUseFailure(ToolUse),
    PostToolBatch {
        #[serde(default)]
        tool_calls: Vec<ToolCall>,
    },
    PermissionRequest {
        tool_name: String,
        tool_input: Option<Value>,
        permission_suggestions: Option<Value>,
    },
    SubagentStart {
        agent_type: Option<String>,
    },
    SubagentStop,
    TaskCreated {
        task_id: Option<String>,
        task_subject: Option<String>,
    },
    TaskCompleted {
        task_id: Option<String>,
        task_subject: Option<String>,
    },
    Stop {
        last_assistant_message: Option<String>,
        background_tasks: Option<Vec<IgnoredAny>>,
    },
    StopFailure {
        error: Option<String>,
    },
    Interrupt,
    ModelInvocation {
        prompt: Option<String>,
        invocation_num: Option<u64>,
    },
    SessionEnd {
        reason: Option<String>,
    },
    Notification {
        notification_type: Option<String>,
    },
    Elicitation {
        mcp_server_name: Option<String>,
        message: Option<String>,
    },
    ElicitationResult,
    CwdChanged {
        new_cwd: Option<String>,
    },
    PostModelSwitch {
        to_model: Option<String>,
    },
    PreCompact,
    PostCompact,
    #[serde(other)]
    Other,
}

pub struct Parsed {
    pub provider: Provider,
    pub common: Common,
    pub event: Event,
}

pub struct Rejected {
    pub reason: String,
    pub detail: Option<serde_json::Error>,
}

fn rejected(reason: String) -> impl FnOnce(serde_json::Error) -> Rejected {
    move |error| Rejected {
        reason,
        detail: Some(error),
    }
}

pub fn parse(meta: &Meta, payload: &[u8]) -> Result<Parsed, Rejected> {
    let (provider, namespace, event) = match meta.event.split_once(':') {
        None => (Provider::Claude, "", meta.event.as_str()),
        Some(("codex", event)) => (Provider::Codex, "codex", event),
        Some(("antigravity", event)) => (Provider::Antigravity, "antigravity", event),
        Some(("copilot", event)) => (Provider::Copilot, "copilot", event),
        Some(_) => {
            let Some((agent, event)) = external_hook(&meta.event) else {
                return Err(Rejected {
                    reason: "invalid provider or event".to_string(),
                    detail: None,
                });
            };
            (Provider::External, &meta.event[..6 + agent.len()], event)
        }
    };
    let normalized = (provider != Provider::Claude)
        .then(|| {
            let mut value: Value = serde_json::from_slice(payload)
                .map_err(rejected("payload is not JSON".to_string()))?;
            normalize(provider, event, &mut value)?;
            Ok(value)
        })
        .transpose()?;
    let mut common = match &normalized {
        Some(value) => Common::deserialize(value),
        None => serde_json::from_slice(payload),
    }
    .map_err(|error| {
        rejected(
            if error.is_data() {
                "payload lacks the common fields"
            } else {
                "payload is not JSON"
            }
            .to_string(),
        )(error)
    })?;
    if provider != Provider::Claude {
        if common.session_id.trim().is_empty() {
            return Err(Rejected {
                reason: "session_id is empty".to_string(),
                detail: None,
            });
        }
        common.session_id = format!("{namespace}:{}", common.session_id);
    }
    if !KNOWN_EVENTS.contains(&common.hook_event_name.as_str())
        && !matches!(
            (provider, common.hook_event_name.as_str()),
            (
                Provider::Codex | Provider::Antigravity | Provider::External,
                "Interrupt"
            ) | (Provider::Antigravity, "ModelInvocation")
        )
    {
        return Err(Rejected {
            reason: format!("unknown event {}", common.hook_event_name),
            detail: None,
        });
    }
    let event = match &normalized {
        Some(value) => Event::deserialize(value),
        None => serde_json::from_slice(payload),
    }
    .map_err(rejected(format!(
        "{} payload is malformed",
        common.hook_event_name
    )))?;
    Ok(Parsed {
        provider,
        common,
        event,
    })
}

fn normalize(provider: Provider, event: &str, value: &mut Value) -> Result<(), Rejected> {
    let rejected = |reason: &str| Rejected {
        reason: reason.to_string(),
        detail: None,
    };
    let payload = value
        .as_object_mut()
        .ok_or_else(|| rejected("expected a JSON object"))?;
    let event_field = if provider == Provider::Antigravity {
        "hookEventName"
    } else {
        "hook_event_name"
    };
    if provider == Provider::External && !payload.contains_key(event_field) {
        payload.insert(event_field.into(), event.into());
    } else if payload.get(event_field).and_then(Value::as_str) != Some(event) {
        return Err(rejected("hook event does not match the configured handler"));
    }
    if provider == Provider::External && event == "SessionStart" && !payload.contains_key("source")
    {
        payload.insert("source".into(), "startup".into());
    }
    if provider == Provider::Copilot
        && event == "SessionStart"
        && payload.get("source").and_then(Value::as_str) == Some("new")
    {
        payload.insert("source".into(), "startup".into());
    }
    if provider != Provider::Antigravity {
        return Ok(());
    }
    let normalized = match event {
        "SessionStart" => {
            payload.insert("source".into(), "startup".into());
            "SessionStart"
        }
        "PreInvocation" => {
            if let Some(prompt) = payload.remove("lastUserInput") {
                payload.insert("prompt".into(), prompt);
            }
            if let Some(number) = payload.remove("invocationNum") {
                payload.insert("invocation_num".into(), number);
            }
            "ModelInvocation"
        }
        "PostToolUse" => {
            if let Some(tool) = payload
                .remove("toolCall")
                .and_then(|value| value.as_object().cloned())
            {
                for (from, to) in [
                    ("id", "tool_use_id"),
                    ("name", "tool_name"),
                    ("args", "tool_input"),
                ] {
                    if let Some(value) = tool.get(from) {
                        payload.insert(to.into(), value.clone());
                    }
                }
            }
            if payload
                .get("error")
                .and_then(Value::as_str)
                .is_some_and(|error| !error.is_empty())
            {
                "PostToolUseFailure"
            } else {
                "PostToolUse"
            }
        }
        "Stop" if payload.get("terminationReason").and_then(Value::as_str) == Some("ERROR") => {
            "StopFailure"
        }
        "Stop"
            if payload.get("terminationReason").and_then(Value::as_str)
                == Some("USER_CANCELED") =>
        {
            "Interrupt"
        }
        "Stop" => {
            if payload.get("fullyIdle").and_then(Value::as_bool) == Some(false) {
                payload.insert("background_tasks".into(), serde_json::json!([null]));
            }
            "Stop"
        }
        _ => return Err(rejected("unsupported Antigravity hook event")),
    };
    for (from, to) in [
        ("conversationId", "session_id"),
        ("transcriptPath", "transcript_path"),
        ("modelName", "model"),
    ] {
        if let Some(value) = payload.remove(from) {
            payload.insert(to.into(), value);
        }
    }
    payload.insert("hook_event_name".into(), normalized.into());
    Ok(())
}
