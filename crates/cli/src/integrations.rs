use crate::doctor::{Check, HooksState, HooksStatus, Level};
use crate::installer::{
    changes, helper_version, install_helper, prune_backups, read_optional, refresh_accounts,
    remove_if_present, uninstall_accounts, unused_backup, write_atomic,
};
use crate::settings::{self, HELPER_FILE_NAME, TextFormat};
use crate::{Context, accounts};
use beacon_core::{Provider, home_dir};
use beacon_protocol::USER_HOME_ENV;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const ANTIGRAVITY_GROUP: &str = "project-graphite-beacon";
const CODEX_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "Stop",
    "Interrupt",
    "SessionEnd",
];
const ANTIGRAVITY_EVENTS: &[&str] = &["SessionStart", "PreInvocation", "PostToolUse", "Stop"];
const COPILOT_EVENTS: &[&str] = &[
    "SessionStart",
    "UserPromptSubmit",
    "PostToolUse",
    "PostToolUseFailure",
    "Stop",
    "SessionEnd",
];
const OTHERS: [Provider; 3] = [Provider::Codex, Provider::Antigravity, Provider::Copilot];
static CHANGES: Mutex<()> = Mutex::new(());

pub fn connected() -> Result<Vec<Integration>, String> {
    let mut found = OTHERS
        .into_iter()
        .map(Integration::resolve)
        .collect::<Result<Vec<_>, _>>()?;
    found.retain(Integration::is_connected);
    Ok(found)
}

pub fn refresh_all(apply: bool) -> Result<Vec<Result<String, String>>, String> {
    let mut outcomes = refresh_accounts(&accounts::claude_paths(None, None)?, apply)?;
    outcomes.extend(
        connected()?
            .iter()
            .map(|integration| integration.change(true, apply)),
    );
    Ok(outcomes)
}

pub fn uninstall_all(apply: bool) -> Result<Vec<Result<String, String>>, String> {
    let mut outcomes = uninstall_accounts(&accounts::claude_paths(None, None)?, apply)?;
    outcomes.extend(OTHERS.map(|provider| Integration::resolve(provider)?.change(false, apply)));
    Ok(outcomes)
}

pub struct Integration {
    provider: Provider,
    path: PathBuf,
    helper: PathBuf,
    source: PathBuf,
    backups: PathBuf,
}

impl Integration {
    pub fn resolve(provider: Provider) -> Result<Self, String> {
        let profile = || {
            std::env::var_os(USER_HOME_ENV)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .ok_or("cannot locate the user's profile")
        };
        let path = match provider {
            Provider::Codex => {
                match std::env::var_os("CODEX_HOME").filter(|value| !value.is_empty()) {
                    Some(dir) => PathBuf::from(dir),
                    None => profile()?.join(".codex"),
                }
                .join("hooks.json")
            }
            Provider::Antigravity => profile()?.join(".gemini").join("config").join("hooks.json"),
            Provider::Copilot => {
                match std::env::var_os("COPILOT_HOME").filter(|value| !value.is_empty()) {
                    Some(dir) => PathBuf::from(dir),
                    None => profile()?.join(".copilot"),
                }
                .join("hooks")
                .join("project-graphite-beacon.json")
            }
            Provider::Claude | Provider::External => {
                return Err("no built-in installer for this provider".to_string());
            }
        };
        let home = home_dir().ok_or("cannot locate the Beacon home")?;
        Ok(Self {
            provider,
            path: std::path::absolute(path).context("cannot resolve hooks.json")?,
            helper: std::path::absolute(
                home.join("bin").join(provider.key()).join(HELPER_FILE_NAME),
            )
            .context("cannot resolve the helper path")?,
            source: std::env::current_exe()
                .context("cannot locate Beacon")?
                .with_file_name(HELPER_FILE_NAME),
            backups: home.join("backups").join(provider.key()),
        })
    }

    fn events(&self) -> &'static [&'static str] {
        match self.provider {
            Provider::Codex => CODEX_EVENTS,
            Provider::Antigravity => ANTIGRAVITY_EVENTS,
            Provider::Copilot => COPILOT_EVENTS,
            Provider::Claude | Provider::External => unreachable!(),
        }
    }

    fn handler(&self, event: &str) -> Result<Value, String> {
        let helper = self
            .helper
            .to_str()
            .ok_or("the Beacon helper path is not valid Unicode")?;
        if self.provider == Provider::Copilot {
            return Ok(
                json!({"type": "command", "exec": helper, "args": [format!("copilot:{event}")], "timeoutSec": 5}),
            );
        }
        if cfg!(windows) && helper.contains(['%', '"', '\r', '\n']) {
            return Err("the Beacon helper path contains a character Windows hook shells cannot quote safely".to_string());
        }
        let command = if cfg!(windows) {
            format!(
                "powershell.exe -NoProfile -NonInteractive -Command \"& '{}' '{}:{event}'\"",
                helper.replace('\'', "''"),
                self.provider.key(),
            )
        } else {
            format!(
                "'{}' '{}:{event}'",
                helper.replace('\'', r"'\''"),
                self.provider.key(),
            )
        };
        Ok(json!({
            "type": "command",
            "command": command,
            "timeout": if self.provider == Provider::Codex && matches!(event, "SessionEnd" | "Interrupt") { 3 } else { 5 },
        }))
    }

    fn owns_handler(&self, handler: &Value, event: &str) -> bool {
        if self.provider == Provider::Copilot {
            return handler
                .get("exec")
                .and_then(Value::as_str)
                .is_some_and(|path| {
                    std::path::Path::new(path)
                        .file_name()
                        .is_some_and(|name| name.eq_ignore_ascii_case(HELPER_FILE_NAME))
                })
                && handler.get("args") == Some(&json!([format!("copilot:{event}")]));
        }
        handler
            .get("command")
            .and_then(Value::as_str)
            .is_some_and(|command| {
                let (start, end) = if cfg!(windows) {
                    (
                        "powershell.exe -NoProfile -NonInteractive -Command \"& '",
                        format!("\\{HELPER_FILE_NAME}' '{}:{event}'\"", self.provider.key()),
                    )
                } else {
                    (
                        "'",
                        format!("/{HELPER_FILE_NAME}' '{}:{event}'", self.provider.key()),
                    )
                };
                command.starts_with(start) && command.ends_with(&end)
            })
    }

    fn expected(&self) -> Result<Map<String, Value>, String> {
        self.events()
            .iter()
            .map(|&event| {
                let handler = self.handler(event)?;
                let entry = if self.provider == Provider::Codex {
                    json!([{"hooks": [handler]}])
                } else if self.provider == Provider::Antigravity && event == "PostToolUse" {
                    json!([{"matcher": "", "hooks": [handler]}])
                } else {
                    json!([handler])
                };
                Ok((event.to_string(), entry))
            })
            .collect()
    }

    fn read(&self) -> Result<Option<Vec<u8>>, String> {
        read_optional(&self.path)
    }

    fn parse(&self, bytes: Option<&[u8]>) -> Result<(Map<String, Value>, TextFormat), String> {
        match bytes {
            Some(bytes) => settings::parse(bytes).context(self.path.display()),
            None => Ok((Map::new(), TextFormat::default())),
        }
    }

    fn hook_map<'a>(
        &self,
        settings: &'a mut Map<String, Value>,
        install: bool,
    ) -> Result<Option<&'a mut Map<String, Value>>, String> {
        if install {
            settings.entry("hooks").or_insert_with(|| json!({}));
        }
        settings
            .get_mut("hooks")
            .map(|hooks| {
                hooks
                    .as_object_mut()
                    .ok_or("hooks must be a JSON object".to_string())
            })
            .transpose()
    }

    fn edit(&self, settings: &mut Map<String, Value>, install: bool) -> Result<(), String> {
        let expected = if install {
            self.expected()?
        } else {
            Map::new()
        };
        if self.provider == Provider::Antigravity {
            if let Some(group) = settings.get(ANTIGRAVITY_GROUP) {
                let owned = group.as_object().is_some_and(|group| {
                    group.iter().all(|(event, entries)| {
                        if event == "enabled" {
                            return entries.is_boolean();
                        }
                        self.events().contains(&event.as_str())
                            && entries.as_array().is_some_and(|entries| {
                                entries.iter().all(|entry| {
                                    if event == "PostToolUse" {
                                        entry.get("hooks").and_then(Value::as_array).is_some_and(
                                            |handlers| {
                                                handlers.iter().all(|handler| {
                                                    self.owns_handler(handler, event)
                                                })
                                            },
                                        )
                                    } else {
                                        self.owns_handler(entry, event)
                                    }
                                })
                            })
                    })
                });
                if !owned {
                    return Err(format!(
                        "the {ANTIGRAVITY_GROUP} hook group contains other handlers"
                    ));
                }
                settings.remove(ANTIGRAVITY_GROUP);
            }
            if install {
                settings.insert(ANTIGRAVITY_GROUP.to_string(), expected.into());
            }
            return Ok(());
        }
        if self.provider == Provider::Copilot && install {
            let version = settings.entry("version").or_insert(json!(1));
            if version != &json!(1) {
                return Err("Copilot hooks must use version 1".to_string());
            }
        }
        let Some(hooks) = self.hook_map(settings, install)? else {
            return Ok(());
        };
        for &event in self.events() {
            if !install && !hooks.contains_key(event) {
                continue;
            }
            let groups = hooks
                .entry(event)
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .ok_or_else(|| format!("{event} hooks must be an array"))?;
            if self.provider == Provider::Copilot {
                if install
                    && groups
                        .iter()
                        .filter(|handler| self.owns_handler(handler, event))
                        .eq(expected[event].as_array().unwrap().iter())
                {
                    continue;
                }
                let before = groups.len();
                groups.retain(|handler| !self.owns_handler(handler, event));
                if install {
                    groups.push(expected[event][0].clone());
                } else if groups.is_empty() && before != 0 {
                    hooks.remove(event);
                }
                continue;
            }
            let owned_count = groups
                .iter()
                .filter_map(|group| group.get("hooks").and_then(Value::as_array))
                .flatten()
                .filter(|handler| self.owns_handler(handler, event))
                .count();
            if owned_count == 0 && !install {
                continue;
            }
            if install
                && owned_count == 1
                && groups.iter().any(|group| expected[event][0] == *group)
            {
                continue;
            }
            groups.retain_mut(|group| {
                let Some(handlers) = group.get_mut("hooks").and_then(Value::as_array_mut) else {
                    return true;
                };
                let count = handlers.len();
                handlers.retain(|handler| !self.owns_handler(handler, event));
                !handlers.is_empty() || count == 0
            });
            if install {
                groups.push(expected[event][0].clone());
            } else if groups.is_empty() {
                hooks.remove(event);
            }
        }
        Ok(())
    }

    pub fn helper(&self) -> &Path {
        &self.helper
    }

    fn is_connected(&self) -> bool {
        self.helper.is_file()
            || self
                .read()
                .ok()
                .flatten()
                .is_some_and(|bytes| String::from_utf8_lossy(&bytes).contains(HELPER_FILE_NAME))
    }

    pub fn check(&self) -> Check {
        let status = self.status();
        let name = self.provider.key();
        match status.state {
            HooksState::Installed => (
                Level::Ok,
                format!("{name}: hooks registered in {}", self.path.display()),
            ),
            HooksState::NotInstalled => (
                Level::Fail,
                format!(
                    "{name}: hooks missing in {}; run `beacon install --provider {name} --yes`",
                    self.path.display()
                ),
            ),
            HooksState::NeedsRepair => (
                Level::Fail,
                format!("{name}: {}", status.problems.join("; ")),
            ),
        }
    }

    pub fn status(&self) -> HooksStatus {
        let mut status = HooksStatus {
            state: HooksState::NotInstalled,
            settings_path: self.path.clone(),
            problems: Vec::new(),
            warnings: Vec::new(),
        };
        let result = (|| {
            let (current, _) = self.parse(self.read()?.as_deref())?;
            if self.provider == Provider::Antigravity && !current.contains_key(ANTIGRAVITY_GROUP) {
                return Ok(());
            }
            let mut without = current.clone();
            self.edit(&mut without, false)?;
            if current == without {
                return Ok(());
            }
            let mut expected = current.clone();
            self.edit(&mut expected, true)?;
            if expected != current {
                return Err(
                    "Beacon's hook registrations are incomplete, disabled or out of date"
                        .to_string(),
                );
            }
            if !self.helper.is_file() {
                return Err(format!(
                    "the Beacon helper is missing at {}",
                    self.helper.display()
                ));
            }
            status.state = HooksState::Installed;
            if self.provider == Provider::Codex {
                status.warnings.push(
                    "In Codex, use /hooks to review and trust Beacon's commands.".to_string(),
                );
            }
            Ok(())
        })();
        if let Err(problem) = result {
            status.state = HooksState::NeedsRepair;
            status.problems.push(problem);
        }
        status
    }

    pub fn change(&self, install: bool, apply: bool) -> Result<String, String> {
        let _changing = CHANGES.lock().map_err(|error| error.to_string())?;
        if install && !self.source.is_file() {
            return Err(format!(
                "the helper was not found next to Beacon: {}",
                self.source.display()
            ));
        }
        let current = self.read()?;
        let (mut settings, format) = self.parse(current.as_deref())?;
        let original = settings.clone();
        self.edit(&mut settings, install)?;
        let target = if settings == original {
            current.clone()
        } else {
            Some(format.write(&settings))
        };
        let mut report = format!("Settings: {}\n", self.path.display());
        report.push_str(&changes(&self.path, current.as_deref(), target.as_deref()));
        if !apply {
            report.push_str("Nothing was changed. Run again with --yes to apply.\n");
            return Ok(report);
        }
        if install {
            install_helper(&self.source, &self.helper)?;
        }
        if target != current {
            if let Some(bytes) = &current {
                std::fs::create_dir_all(&self.backups)
                    .context("cannot create the backups directory")?;
                std::fs::write(unused_backup(&self.backups, ".json"), bytes)
                    .context("cannot back up hooks.json")?;
                prune_backups(&self.backups, ".json", &[]);
            }
            if self.read()? != current {
                return Err("the hook settings changed during setup. Try again.".to_string());
            }
            write_atomic(
                &self.path,
                target.as_deref().expect("changed settings have a target"),
            )?;
        }
        if !install {
            remove_if_present(&helper_version(&self.helper))?;
            remove_if_present(&self.helper)?;
        }
        report.push_str(if install {
            "Installed.\n"
        } else {
            "Uninstalled.\n"
        });
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TempDir;

    #[test]
    fn provider_install_round_trips_without_replacing_other_hooks() {
        for (provider, existing) in [
            (
                Provider::Codex,
                json!({"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "other"}]}], "PermissionRequest": []}}),
            ),
            (
                Provider::Antigravity,
                json!({"other": {"Stop": [{"type": "command", "command": "other"}]}}),
            ),
            (
                Provider::Copilot,
                json!({"version": 1, "hooks": {"Stop": [{"type": "command", "exec": "other.exe"}]}}),
            ),
        ] {
            let root = TempDir::new(provider.key());
            let integration = Integration {
                provider,
                path: root.0.join("hooks.json"),
                helper: root.0.join("beacon home").join(HELPER_FILE_NAME),
                source: root.0.join("helper.exe"),
                backups: root.0.join("backups"),
            };
            std::fs::write(&integration.source, b"helper").unwrap();
            std::fs::write(&integration.path, existing.to_string()).unwrap();
            integration.change(true, false).unwrap();
            assert_eq!(integration.status().state, HooksState::NotInstalled);
            assert!(!integration.is_connected());
            integration.change(true, true).unwrap();
            assert!(integration.is_connected());
            assert_eq!(integration.check().0, Level::Ok);
            std::fs::remove_file(&integration.helper).unwrap();
            assert!(integration.is_connected());
            assert_eq!(integration.check().0, Level::Fail);
            integration.change(true, true).unwrap();
            let first = integration.read().unwrap();
            assert_eq!(integration.status().state, HooksState::Installed);
            integration.change(true, true).unwrap();
            assert_eq!(integration.read().unwrap(), first);
            integration.change(false, true).unwrap();
            assert_eq!(integration.status().state, HooksState::NotInstalled);
            assert!(!integration.helper.exists());
            assert!(!helper_version(&integration.helper).exists());
            let after: Value =
                serde_json::from_slice(&integration.read().unwrap().unwrap()).unwrap();
            assert_eq!(after, existing);
        }
    }
}
