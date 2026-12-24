use crate::wait::WaitTarget;
use beacon_core::{Decision, Provider};
use beacon_protocol::external_hook;
use serde_json::{Map, Value, json};
use std::path::PathBuf;

pub const USAGE: &str = "\
Usage:
  beacon daemon
  beacon stop
  beacon status [--watch] [--json] [--all] [--account <name>]
  beacon track <agent> <event>
  beacon decide <id> allow
  beacon decide <id> deny [--message <text>] [--stop]
  beacon decide <id> answer \"<question>=<label>\" ...
  beacon decide <id> always \"<Tool(specifier)>\" [--scope session|local|project|user]
  beacon ack <session-id-or-unique-prefix>
  beacon dismiss <session-id-or-unique-prefix>
  beacon undismiss <session-id-or-unique-prefix>
  beacon jump <session-id-or-unique-prefix>
  beacon where <session-id-or-unique-prefix>
  beacon prompt <session-id-or-unique-prefix> \"<text>\"
  beacon wait <session-id-or-unique-prefix> [--timeout <seconds>] [--until done|needs-you|ended]
  beacon notify \"<message>\" [--title <text>]
  beacon snooze <session-id-or-unique-prefix|all> <minutes>
  beacon unsnooze <session-id-or-unique-prefix|all>
  beacon usage [--refresh]
  beacon install [--provider claude|codex|antigravity|copilot] [--settings <claude-path> | --account <name>] [--yes]
  beacon install --connected [--yes]
  beacon uninstall [--provider claude|codex|antigravity|copilot] [--settings <claude-path> | --account <name>] [--yes]
  beacon uninstall --all [--yes]
  beacon doctor [--settings <path> | --account <name>]
  beacon help

Wait blocks until the session reaches the state and returns at once when it is
already there. --until defaults to done. done is a finished turn (done or idle),
needs-you is a permission, question, plan or input request, a stall or an API
error, and ended is a closed session. Without --timeout it waits indefinitely.
Wait exit codes: 0 the state was reached, 1 an error such as no running core or
no matching session, 2 the timeout passed, 3 the session ended before it reached
the state, 4 the turn stopped with an API error while waiting for done.
Notify shows a notification through the running Beacon app and fails when no app
is running. It respects the app's Notifications setting.

Track reads one JSON object from standard input. Include a string session_id and
optionally cwd and model. Choose a lowercase agent ID such as my-agent.
Events: SessionStart, UserPromptSubmit, PreToolUse, PostToolUse,
PostToolUseFailure, Stop, StopFailure, Interrupt, SessionEnd.
Use prompt with UserPromptSubmit, tool_name with tool events, error with
StopFailure, and last_assistant_message with Stop.
";

#[derive(Debug, PartialEq)]
pub enum Command {
    Help,
    Daemon,
    Stop,
    Track {
        tag: String,
    },
    Status {
        watch: bool,
        json: bool,
        all: bool,
        account: Option<String>,
    },
    Decide {
        id: u64,
        decision: Decision,
    },
    Ack {
        session: String,
    },
    Dismiss {
        session: String,
    },
    Undismiss {
        session: String,
    },
    Jump {
        session: String,
    },
    Where {
        session: String,
    },
    Prompt {
        session: String,
        text: String,
    },
    Snooze {
        session: Option<String>,
        minutes: u64,
    },
    Unsnooze {
        session: Option<String>,
    },
    Wait {
        session: String,
        timeout: Option<u64>,
        until: WaitTarget,
    },
    Notify {
        message: String,
        title: Option<String>,
    },
    Usage {
        refresh: bool,
    },
    Install {
        settings: Option<PathBuf>,
        account: Option<String>,
        yes: bool,
    },
    Uninstall {
        settings: Option<PathBuf>,
        account: Option<String>,
        yes: bool,
    },
    UninstallAll {
        yes: bool,
    },
    Refresh {
        yes: bool,
    },
    Integration {
        provider: Provider,
        install: bool,
        yes: bool,
    },
    Doctor {
        settings: Option<PathBuf>,
        account: Option<String>,
    },
}

#[derive(Default)]
struct Options {
    switches: Vec<String>,
    values: Vec<(String, String)>,
}

impl Options {
    fn parse(args: &[String], switches: &[&str], valued: &[&str]) -> Result<Options, String> {
        let mut options = Options::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if switches.contains(&arg.as_str()) {
                options.switches.push(arg.clone());
            } else if valued.contains(&arg.as_str()) {
                let value = args
                    .next()
                    .filter(|value| {
                        !switches.contains(&value.as_str()) && !valued.contains(&value.as_str())
                    })
                    .ok_or_else(|| format!("{arg} needs a value"))?;
                options.values.push((arg.clone(), value.clone()));
            } else {
                return Err(format!("unexpected argument: {arg}"));
            }
        }
        Ok(options)
    }

    fn has(&self, switch: &str) -> bool {
        self.switches.iter().any(|given| given == switch)
    }

    fn value(&self, name: &str) -> Option<String> {
        self.values
            .iter()
            .rev()
            .find(|(given, _)| given == name)
            .map(|(_, value)| value.clone())
    }
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some((command, rest)) = args.split_first() else {
        return Ok(Command::Help);
    };
    match (command.as_str(), rest) {
        ("help" | "--help" | "-h", []) => Ok(Command::Help),
        ("daemon", []) => Ok(Command::Daemon),
        ("stop", []) => Ok(Command::Stop),
        ("track", [agent, event]) => {
            let tag = format!("agent:{agent}:{event}");
            external_hook(&tag).ok_or("invalid agent ID or tracking event")?;
            Ok(Command::Track { tag })
        }
        ("status", _) => {
            let options = Options::parse(rest, &["--watch", "--json", "--all"], &["--account"])?;
            Ok(Command::Status {
                watch: options.has("--watch"),
                json: options.has("--json"),
                all: options.has("--all"),
                account: options.value("--account"),
            })
        }
        ("decide", _) => parse_decide(rest),
        ("ack", [session]) => Ok(Command::Ack {
            session: session.clone(),
        }),
        ("dismiss", [session]) => Ok(Command::Dismiss {
            session: session.clone(),
        }),
        ("undismiss", [session]) => Ok(Command::Undismiss {
            session: session.clone(),
        }),
        ("jump", [session]) => Ok(Command::Jump {
            session: session.clone(),
        }),
        ("where", [session]) => Ok(Command::Where {
            session: session.clone(),
        }),
        ("prompt", [session, text]) => Ok(Command::Prompt {
            session: session.clone(),
            text: text.clone(),
        }),
        ("snooze", [session, minutes]) => Ok(Command::Snooze {
            session: session_or_all(session),
            minutes: minutes
                .parse::<u64>()
                .ok()
                .filter(|minutes| *minutes > 0)
                .ok_or_else(|| format!("not a number of minutes: {minutes}"))?,
        }),
        ("unsnooze", [session]) => Ok(Command::Unsnooze {
            session: session_or_all(session),
        }),
        ("wait", [session, options @ ..]) if !session.starts_with('-') => {
            let options = Options::parse(options, &[], &["--timeout", "--until"])?;
            Ok(Command::Wait {
                session: session.clone(),
                timeout: options
                    .value("--timeout")
                    .map(|seconds| {
                        seconds
                            .parse::<u64>()
                            .ok()
                            .filter(|seconds| *seconds > 0)
                            .ok_or_else(|| format!("not a number of seconds: {seconds}"))
                    })
                    .transpose()?,
                until: options
                    .value("--until")
                    .map_or(Ok(WaitTarget::Done), |until| {
                        WaitTarget::parse(&until).ok_or_else(|| {
                            format!("unknown state {until}: expected done, needs-you or ended")
                        })
                    })?,
            })
        }
        ("notify", [message, options @ ..])
            if !message.starts_with('-') && !message.trim().is_empty() =>
        {
            Ok(Command::Notify {
                message: message.clone(),
                title: Options::parse(options, &[], &["--title"])?.value("--title"),
            })
        }
        ("usage", _) => Ok(Command::Usage {
            refresh: Options::parse(rest, &["--refresh"], &[])?.has("--refresh"),
        }),
        ("uninstall", options) if options.iter().any(|option| option == "--all") => {
            Ok(Command::UninstallAll {
                yes: Options::parse(options, &["--all", "--yes"], &[])?.has("--yes"),
            })
        }
        ("install", options) if options.iter().any(|option| option == "--connected") => {
            Ok(Command::Refresh {
                yes: Options::parse(options, &["--connected", "--yes"], &[])?.has("--yes"),
            })
        }
        ("install" | "uninstall", _) => {
            let options =
                Options::parse(rest, &["--yes"], &["--settings", "--provider", "--account"])?;
            let (settings, account) = claude_target(&options)?;
            let yes = options.has("--yes");
            if let Some(provider) = options.value("--provider") {
                let provider = Provider::from_key(&provider).ok_or("unknown hook provider")?;
                if provider != Provider::Claude {
                    if settings.is_some() || account.is_some() {
                        return Err("--settings and --account apply to Claude Code".to_string());
                    }
                    return Ok(Command::Integration {
                        provider,
                        install: command == "install",
                        yes,
                    });
                }
            }
            Ok(if command == "install" {
                Command::Install {
                    settings,
                    account,
                    yes,
                }
            } else {
                Command::Uninstall {
                    settings,
                    account,
                    yes,
                }
            })
        }
        ("doctor", _) => {
            let (settings, account) =
                claude_target(&Options::parse(rest, &[], &["--settings", "--account"])?)?;
            Ok(Command::Doctor { settings, account })
        }
        _ => Err(format!("unknown command: {}", args.join(" "))),
    }
}

fn claude_target(options: &Options) -> Result<(Option<PathBuf>, Option<String>), String> {
    let (settings, account) = (
        options.value("--settings").map(PathBuf::from),
        options.value("--account"),
    );
    if settings.is_some() && account.is_some() {
        return Err("--settings and --account cannot be used together".to_string());
    }
    Ok((settings, account))
}

fn session_or_all(session: &str) -> Option<String> {
    (session != "all").then(|| session.to_string())
}

fn parse_decide(args: &[String]) -> Result<Command, String> {
    let [id, verb, rest @ ..] = args else {
        return Err("decide needs a decision id and allow, always, deny or answer".to_string());
    };
    let id = id
        .parse::<u64>()
        .map_err(|_| format!("not a decision id: {id}"))?;
    let decision = match (verb.as_str(), rest) {
        ("allow", []) => Decision::Allow,
        ("deny", _) => {
            let options = Options::parse(rest, &["--stop"], &["--message"])?;
            let message = options.value("--message");
            if options.has("--stop") {
                Decision::DenyAndStop { message }
            } else {
                Decision::Deny { message }
            }
        }
        ("always", [rule, options @ ..]) => {
            let scope = Options::parse(options, &[], &["--scope"])?.value("--scope");
            Decision::AllowAlways {
                permissions: vec![always_rule(rule, scope.as_deref().unwrap_or("session"))?],
            }
        }
        ("answer", [_, ..]) => Decision::Answer {
            answers: rest
                .iter()
                .map(|pair| answer(pair))
                .collect::<Result<Map<String, Value>, String>>()?,
        },
        _ => return Err(format!("unknown decision: {}", args[1..].join(" "))),
    };
    Ok(Command::Decide { id, decision })
}

fn always_rule(rule: &str, scope: &str) -> Result<Value, String> {
    let destination = match scope {
        "session" => "session",
        "local" => "localSettings",
        "project" => "projectSettings",
        "user" => "userSettings",
        _ => {
            return Err(format!(
                "unknown scope {scope}: expected session, local, project or user"
            ));
        }
    };
    let parsed = match rule.split_once('(') {
        None => Some((rule, None)),
        Some((tool, rest)) => rest
            .strip_suffix(')')
            .filter(|content| !content.is_empty())
            .map(|content| (tool, Some(content))),
    };
    let Some((tool, content)) = parsed.filter(|(tool, _)| {
        !tool.is_empty()
            && !tool.starts_with('-')
            && !tool.contains(|character: char| character.is_whitespace() || character == ')')
    }) else {
        return Err(format!(
            "expected a rule like Bash or Bash(npm test *), got: {rule}"
        ));
    };
    let mut entry = json!({"toolName": tool});
    if let Some(content) = content {
        entry["ruleContent"] = json!(content);
    }
    Ok(
        json!({"type": "addRules", "rules": [entry], "behavior": "allow", "destination": destination}),
    )
}

fn answer(pair: &str) -> Result<(String, Value), String> {
    match pair.rsplit_once('=') {
        Some((question, label)) if !question.is_empty() && !label.is_empty() => {
            Ok((question.to_string(), Value::String(label.to_string())))
        }
        _ => Err(format!("expected \"<question>=<label>\", got: {pair}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parsed(line: &[&str]) -> Result<Command, String> {
        parse(&line.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn track_accepts_observation_events_for_custom_agents() {
        assert_eq!(
            parsed(&["track", "my-agent", "Stop"]),
            Ok(Command::Track {
                tag: "agent:my-agent:Stop".to_string()
            })
        );
        assert!(parsed(&["track", "my-agent", "PermissionRequest"]).is_err());
        assert!(parsed(&["track", "codex", "Stop"]).is_err());
        assert!(parsed(&["track", "two:parts", "Stop"]).is_err());
    }

    #[test]
    fn simple_commands_parse() {
        assert_eq!(parsed(&[]), Ok(Command::Help));
        assert_eq!(parsed(&["help"]), Ok(Command::Help));
        assert_eq!(parsed(&["daemon"]), Ok(Command::Daemon));
        assert_eq!(parsed(&["stop"]), Ok(Command::Stop));
        assert_eq!(
            parsed(&["status"]),
            Ok(Command::Status {
                watch: false,
                json: false,
                all: false,
                account: None
            })
        );
        assert_eq!(
            parsed(&["status", "--json", "--watch"]),
            Ok(Command::Status {
                watch: true,
                json: true,
                all: false,
                account: None
            })
        );
        assert_eq!(
            parsed(&["ack", "4c2c"]),
            Ok(Command::Ack {
                session: "4c2c".to_string()
            })
        );
    }

    #[test]
    fn dismiss_and_status_all_parse() {
        assert_eq!(
            parsed(&["dismiss", "4c2c"]),
            Ok(Command::Dismiss {
                session: "4c2c".to_string()
            })
        );
        assert_eq!(
            parsed(&["status", "--all"]),
            Ok(Command::Status {
                watch: false,
                json: false,
                all: true,
                account: None
            })
        );
        for line in [&["dismiss"][..], &["dismiss", "a", "b"], &["status", "all"]] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
        assert!(USAGE.contains("beacon dismiss <session-id-or-unique-prefix>"));
        assert!(USAGE.contains("beacon status [--watch] [--json] [--all]"));
    }

    #[test]
    fn undismiss_parses_and_is_in_the_usage() {
        assert_eq!(
            parsed(&["undismiss", "4c2c"]),
            Ok(Command::Undismiss {
                session: "4c2c".to_string()
            })
        );
        for line in [&["undismiss"][..], &["undismiss", "a", "b"]] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
        assert!(USAGE.contains("beacon undismiss <session-id-or-unique-prefix>"));
    }

    #[test]
    fn snooze_and_usage_commands_parse() {
        assert_eq!(
            parsed(&["snooze", "4c2c", "30"]),
            Ok(Command::Snooze {
                session: Some("4c2c".to_string()),
                minutes: 30
            })
        );
        assert_eq!(
            parsed(&["snooze", "all", "5"]),
            Ok(Command::Snooze {
                session: None,
                minutes: 5
            })
        );
        assert_eq!(
            parsed(&["unsnooze", "4c2c"]),
            Ok(Command::Unsnooze {
                session: Some("4c2c".to_string())
            })
        );
        assert_eq!(
            parsed(&["unsnooze", "all"]),
            Ok(Command::Unsnooze { session: None })
        );
        assert_eq!(parsed(&["usage"]), Ok(Command::Usage { refresh: false }));
        assert_eq!(
            parsed(&["usage", "--refresh"]),
            Ok(Command::Usage { refresh: true })
        );
        for line in [
            &["snooze"][..],
            &["snooze", "all"],
            &["snooze", "all", "0"],
            &["snooze", "all", "-5"],
            &["snooze", "all", "soon"],
            &["snooze", "a", "5", "extra"],
            &["unsnooze"],
            &["unsnooze", "a", "b"],
            &["usage", "--json"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
    }

    #[test]
    fn wait_parses_a_session_a_timeout_and_a_target() {
        assert_eq!(
            parsed(&["wait", "4c2c"]),
            Ok(Command::Wait {
                session: "4c2c".to_string(),
                timeout: None,
                until: WaitTarget::Done
            })
        );
        assert_eq!(
            parsed(&["wait", "4c2c", "--until", "needs-you", "--timeout", "90"]),
            Ok(Command::Wait {
                session: "4c2c".to_string(),
                timeout: Some(90),
                until: WaitTarget::NeedsYou
            })
        );
        assert_eq!(
            parsed(&["wait", "4c2c", "--until", "ended"]),
            Ok(Command::Wait {
                session: "4c2c".to_string(),
                timeout: None,
                until: WaitTarget::Ended
            })
        );
        for line in [
            &["wait"][..],
            &["wait", "--timeout", "5"],
            &["wait", "a", "b"],
            &["wait", "a", "--timeout"],
            &["wait", "a", "--timeout", "0"],
            &["wait", "a", "--timeout", "-3"],
            &["wait", "a", "--timeout", "soon"],
            &["wait", "a", "--until", "finished"],
            &["wait", "a", "--until"],
            &["wait", "a", "--json"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
    }

    #[test]
    fn wait_and_notify_document_their_options_and_exit_codes() {
        assert!(USAGE.contains(
            "beacon wait <session-id-or-unique-prefix> [--timeout <seconds>] [--until done|needs-you|ended]"
        ));
        assert!(USAGE.contains("beacon notify \"<message>\" [--title <text>]"));
        for code in [
            "0 the state was reached",
            "2 the timeout passed",
            "3 the session ended",
            "4 the turn stopped",
        ] {
            assert!(USAGE.contains(code), "{code}");
        }
    }

    #[test]
    fn notify_parses_a_message_and_an_optional_title() {
        assert_eq!(
            parsed(&["notify", "Build finished"]),
            Ok(Command::Notify {
                message: "Build finished".to_string(),
                title: None
            })
        );
        assert_eq!(
            parsed(&["notify", "Build finished", "--title", "CI"]),
            Ok(Command::Notify {
                message: "Build finished".to_string(),
                title: Some("CI".to_string())
            })
        );
        for line in [
            &["notify"][..],
            &["notify", ""],
            &["notify", "  "],
            &["notify", "--title", "CI", "text"],
            &["notify", "text", "--title"],
            &["notify", "a", "b"],
            &["notify", "a", "--sound", "x"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
    }

    #[test]
    fn decisions_parse() {
        assert_eq!(
            parsed(&["decide", "7", "allow"]),
            Ok(Command::Decide {
                id: 7,
                decision: Decision::Allow
            })
        );
        assert_eq!(
            parsed(&["decide", "7", "deny"]),
            Ok(Command::Decide {
                id: 7,
                decision: Decision::Deny { message: None }
            })
        );
        assert_eq!(
            parsed(&["decide", "7", "deny", "--stop", "--message", "not now"]),
            Ok(Command::Decide {
                id: 7,
                decision: Decision::DenyAndStop {
                    message: Some("not now".to_string())
                }
            })
        );
        let Ok(Command::Decide {
            decision: Decision::Answer { answers },
            ..
        }) = parsed(&["decide", "2", "answer", "Which db?=Postgres", "a=b=c"])
        else {
            panic!("expected answers");
        };
        assert_eq!(
            Value::Object(answers),
            json!({"Which db?": "Postgres", "a=b": "c"})
        );
    }

    fn always(line: &[&str]) -> Value {
        let Ok(Command::Decide {
            id: 4,
            decision: Decision::AllowAlways { permissions },
        }) = parsed(line)
        else {
            panic!("expected an always decision for {line:?}");
        };
        Value::Array(permissions)
    }

    #[test]
    fn always_builds_one_add_rules_entry() {
        assert_eq!(
            serde_json::to_string(&always(&["decide", "4", "always", "Bash(node -e *)"])).unwrap(),
            r#"[{"type":"addRules","rules":[{"toolName":"Bash","ruleContent":"node -e *"}],"behavior":"allow","destination":"session"}]"#
        );
        assert_eq!(
            always(&["decide", "4", "always", "WebFetch", "--scope", "user"]),
            json!([{"type": "addRules", "rules": [{"toolName": "WebFetch"}], "behavior": "allow", "destination": "userSettings"}])
        );
        assert_eq!(
            always(&[
                "decide",
                "4",
                "always",
                "Bash(node -e \"console.log('x')\")",
                "--scope",
                "local"
            ]),
            json!([{"type": "addRules", "rules": [{"toolName": "Bash", "ruleContent": "node -e \"console.log('x')\""}], "behavior": "allow", "destination": "localSettings"}])
        );
        assert_eq!(
            always(&["decide", "4", "always", "mcp__github", "--scope", "project"])[0]["destination"],
            "projectSettings"
        );
        for line in [
            &["decide", "4", "always"][..],
            &["decide", "4", "always", "Bash("],
            &["decide", "4", "always", "Bash()"],
            &["decide", "4", "always", "(npm test)"],
            &["decide", "4", "always", "Bash(x) extra"],
            &["decide", "4", "always", "Bash(x)y"],
            &["decide", "4", "always", "Read File"],
            &["decide", "4", "always", "Bash", "--scope", "everywhere"],
            &["decide", "4", "always", "Bash", "--scope"],
            &["decide", "4", "always", "Bash", "--global"],
            &["decide", "4", "always", "--scope"],
            &["decide", "4", "always", "--scope", "user"],
            &["decide", "4", "always", "-Bash(ls)"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
    }

    #[test]
    fn installer_commands_parse() {
        assert_eq!(
            parsed(&["install"]),
            Ok(Command::Install {
                settings: None,
                account: None,
                yes: false
            })
        );
        assert_eq!(
            parsed(&["uninstall", "--yes", "--settings", r"C:\t\s.json"]),
            Ok(Command::Uninstall {
                settings: Some(PathBuf::from(r"C:\t\s.json")),
                account: None,
                yes: true
            })
        );
        assert_eq!(
            parsed(&["doctor", "--settings", "s.json"]),
            Ok(Command::Doctor {
                settings: Some(PathBuf::from("s.json")),
                account: None
            })
        );
    }

    #[test]
    fn refreshing_what_is_connected_takes_no_single_target() {
        assert_eq!(
            parsed(&["install", "--connected", "--yes"]),
            Ok(Command::Refresh { yes: true })
        );
        assert!(parsed(&["install", "--connected", "--provider", "codex"]).is_err());
        assert!(parsed(&["uninstall", "--connected"]).is_err());
    }

    #[test]
    fn uninstall_all_takes_no_single_target() {
        assert_eq!(
            parsed(&["uninstall", "--all"]),
            Ok(Command::UninstallAll { yes: false })
        );
        assert_eq!(
            parsed(&["uninstall", "--yes", "--all"]),
            Ok(Command::UninstallAll { yes: true })
        );
        for target in ["--account", "--provider", "--settings"] {
            assert!(parsed(&["uninstall", "--all", target, "codex"]).is_err());
        }
        assert!(parsed(&["install", "--all"]).is_err());
        assert!(USAGE.contains("beacon uninstall --all [--yes]"));
    }

    #[test]
    fn the_account_option_selects_a_claude_account_instead_of_a_settings_path() {
        assert_eq!(
            parsed(&["install", "--account", "Personal", "--yes"]),
            Ok(Command::Install {
                settings: None,
                account: Some("Personal".to_string()),
                yes: true
            })
        );
        assert_eq!(
            parsed(&["uninstall", "--account", "spare"]),
            Ok(Command::Uninstall {
                settings: None,
                account: Some("spare".to_string()),
                yes: false
            })
        );
        assert_eq!(
            parsed(&["doctor", "--account", "Client"]),
            Ok(Command::Doctor {
                settings: None,
                account: Some("Client".to_string())
            })
        );
        assert_eq!(
            parsed(&["status", "--account", "Client", "--json"]),
            Ok(Command::Status {
                watch: false,
                json: true,
                all: false,
                account: Some("Client".to_string())
            })
        );
        for line in [
            &["install", "--account", "a", "--settings", "s.json"][..],
            &["doctor", "--settings", "s.json", "--account", "a"],
            &["install", "--provider", "codex", "--account", "a"],
            &["install", "--account"],
            &["status", "--account", "--json"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
    }

    #[test]
    fn jump_and_where_parse() {
        assert_eq!(
            parsed(&["jump", "4c2c"]),
            Ok(Command::Jump {
                session: "4c2c".to_string()
            })
        );
        assert_eq!(
            parsed(&["where", "4c2c"]),
            Ok(Command::Where {
                session: "4c2c".to_string()
            })
        );
        for line in [
            &["jump"][..],
            &["jump", "a", "b"],
            &["where"],
            &["where", "a", "--json"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
        assert!(USAGE.contains("beacon jump <session-id-or-unique-prefix>"));
        assert!(USAGE.contains("beacon where <session-id-or-unique-prefix>"));
    }

    #[test]
    fn prompt_parses_one_session_and_one_text() {
        assert_eq!(
            parsed(&["prompt", "4c2c", "Reply with PINEAPPLE."]),
            Ok(Command::Prompt {
                session: "4c2c".to_string(),
                text: "Reply with PINEAPPLE.".to_string()
            })
        );
        for line in [
            &["prompt"][..],
            &["prompt", "4c2c"],
            &["prompt", "a", "b", "c"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
        assert!(USAGE.contains("beacon prompt <session-id-or-unique-prefix> \"<text>\""));
    }

    #[test]
    fn message_followed_by_a_flag_is_missing_its_text() {
        for line in [
            &["decide", "1", "deny", "--message", "--stop"][..],
            &["decide", "1", "deny", "--stop", "--message"],
            &["decide", "1", "deny", "--message", "--message", "x"],
        ] {
            let error = parsed(line).unwrap_err();
            assert!(
                error.contains("--message needs a value"),
                "{line:?}: {error}"
            );
        }
    }

    #[test]
    fn bad_input_is_refused() {
        for line in [
            &["frobnicate"][..],
            &["daemon", "now"],
            &["stop", "--force"],
            &["status", "--colour"],
            &["decide"],
            &["decide", "x", "allow"],
            &["decide", "1", "allow", "extra"],
            &["decide", "1", "maybe"],
            &["decide", "1", "answer"],
            &["decide", "1", "answer", "no-equals"],
            &["decide", "1", "deny", "--message"],
            &["ack"],
            &["ack", "a", "b"],
            &["install", "--force"],
            &["doctor", "--yes"],
            &["help", "me"],
        ] {
            assert!(parsed(line).is_err(), "{line:?}");
        }
    }
}
