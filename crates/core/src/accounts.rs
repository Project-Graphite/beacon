use crate::server::write_atomic;
use beacon_protocol::USER_HOME_ENV;
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

const ACCOUNTS_FILE: &str = "accounts.json";
const DEFAULT_DIR: &str = ".claude";
const DEFAULT_NAME: &str = "Default";
const PROFILES_DIR: &str = ".claude-profiles";
const PROJECTS_DIR: &str = "projects";
const CLAUDE_JSON: &str = ".claude.json";
const CONFIG_MARKERS: [&str; 4] = [
    "settings.json",
    CLAUDE_JSON,
    ".credentials.json",
    PROJECTS_DIR,
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub name: String,
    pub config_dir: PathBuf,
    pub custom: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    custom_dirs: Vec<PathBuf>,
}

impl Account {
    fn new(config_dir: PathBuf, custom: bool) -> Account {
        Account {
            name: name_of(&config_dir),
            config_dir,
            custom,
        }
    }

    pub fn settings_path(&self) -> PathBuf {
        self.config_dir.join("settings.json")
    }

    pub fn projects_dir(&self) -> PathBuf {
        self.config_dir.join(PROJECTS_DIR)
    }

    pub fn claude_json(&self) -> PathBuf {
        let beside = self.config_dir.with_file_name(CLAUDE_JSON);
        if self.config_dir.file_name() == Some(OsStr::new(DEFAULT_DIR)) && beside.is_file() {
            beside
        } else {
            self.config_dir.join(CLAUDE_JSON)
        }
    }
}

fn name_of(config_dir: &Path) -> String {
    match config_dir.file_name().and_then(OsStr::to_str) {
        Some(DEFAULT_DIR) | None => DEFAULT_NAME.to_string(),
        Some(name) => name.to_string(),
    }
}

fn dir_key(dir: &Path) -> String {
    let text = dir.to_string_lossy();
    if cfg!(windows) {
        text.replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    } else {
        text.trim_end_matches('/').to_string()
    }
}

fn same_dir(left: &Path, right: &Path) -> bool {
    dir_key(left) == dir_key(right)
}

fn looks_like_config_dir(dir: &Path) -> bool {
    CONFIG_MARKERS
        .iter()
        .any(|marker| dir.join(marker).exists())
}

pub fn detect(
    user_profile: Option<&Path>,
    env_dir: Option<&Path>,
    custom_dirs: &[PathBuf],
) -> Vec<Account> {
    let default = user_profile.map(|profile| profile.join(DEFAULT_DIR));
    let mut profiles: Vec<PathBuf> = user_profile
        .and_then(|profile| std::fs::read_dir(profile.join(PROFILES_DIR)).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && looks_like_config_dir(path))
        .collect();
    profiles.sort_by_key(|path| dir_key(path));
    let mut accounts: Vec<Account> = Vec::new();
    let found = default
        .iter()
        .filter(|dir| looks_like_config_dir(dir))
        .cloned()
        .chain(env_dir.map(Path::to_path_buf))
        .chain(profiles)
        .map(|dir| (dir, false))
        .chain(custom_dirs.iter().map(|dir| (dir.clone(), true)));
    for (dir, custom) in found {
        if !accounts
            .iter()
            .any(|account| same_dir(&account.config_dir, &dir))
        {
            accounts.push(Account::new(dir, custom));
        }
    }
    if accounts.is_empty() {
        accounts.extend(default.map(|dir| Account::new(dir, false)));
    }
    accounts
}

pub fn list(home: &Path) -> Vec<Account> {
    detect(
        std::env::var_os(USER_HOME_ENV)
            .map(PathBuf::from)
            .as_deref(),
        std::env::var_os("CLAUDE_CONFIG_DIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .as_deref(),
        &read_custom(home).unwrap_or_default(),
    )
}

pub fn find<'a>(accounts: &'a [Account], wanted: &str) -> Result<&'a Account, String> {
    if let Some(account) = accounts
        .iter()
        .find(|account| same_dir(&account.config_dir, Path::new(wanted)))
    {
        return Ok(account);
    }
    let named: Vec<&Account> = accounts
        .iter()
        .filter(|account| account.name.eq_ignore_ascii_case(wanted))
        .collect();
    match named.as_slice() {
        [account] => Ok(account),
        [] => Err(format!(
            "no account named {wanted}; known accounts: {}",
            accounts
                .iter()
                .map(|account| account.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )),
        several => Err(format!(
            "{wanted} matches {} accounts; pass the config folder instead: {}",
            several.len(),
            several
                .iter()
                .map(|account| account.config_dir.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

pub fn config_dir_of_transcript(transcript: &Path) -> Option<&Path> {
    let projects = transcript.parent()?.parent()?;
    if projects.file_name()?.eq_ignore_ascii_case(PROJECTS_DIR) {
        projects.parent()
    } else {
        None
    }
}

pub fn name_from_transcript(transcript: &str) -> Option<String> {
    config_dir_of_transcript(Path::new(transcript)).map(name_of)
}

fn read_custom(home: &Path) -> Result<Vec<PathBuf>, String> {
    let path = home.join(ACCOUNTS_FILE);
    match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice::<Stored>(&bytes)
            .map(|stored| stored.custom_dirs)
            .map_err(|error| format!("{}: {error}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn write_custom(home: &Path, custom_dirs: Vec<PathBuf>) -> Result<(), String> {
    let path = home.join(ACCOUNTS_FILE);
    std::fs::create_dir_all(home)
        .and_then(|()| write_atomic(&path, &serde_json::to_vec_pretty(&Stored { custom_dirs })?))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

pub fn add_custom(home: &Path, known: &[Account], dir: &Path) -> Result<(), String> {
    let dir = std::path::absolute(dir)
        .map_err(|error| format!("cannot resolve {}: {error}", dir.display()))?;
    if !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    if known
        .iter()
        .any(|account| same_dir(&account.config_dir, &dir))
    {
        return Err(format!("{} is already an account", dir.display()));
    }
    let mut custom_dirs = read_custom(home)?;
    custom_dirs.push(dir);
    write_custom(home, custom_dirs)
}

pub fn remove_custom(home: &Path, dir: &Path) -> Result<(), String> {
    let mut custom_dirs = read_custom(home)?;
    let before = custom_dirs.len();
    custom_dirs.retain(|stored| !same_dir(stored, dir));
    if custom_dirs.len() == before {
        return Err(format!(
            "{} is not an account you added; detected accounts cannot be removed",
            dir.display()
        ));
    }
    write_custom(home, custom_dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let path = std::env::temp_dir().join(format!(
                "beacon-accounts-{name}-{}-{}",
                std::process::id(),
                crate::log::now_ms()
            ));
            std::fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }

        fn dir(&self, relative: &str) -> PathBuf {
            let path = self.0.join(relative);
            std::fs::create_dir_all(&path).unwrap();
            path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn names(accounts: &[Account]) -> Vec<&str> {
        accounts
            .iter()
            .map(|account| account.name.as_str())
            .collect()
    }

    #[test]
    fn the_default_folder_and_each_profile_that_looks_like_a_config_dir_are_detected() {
        let temp = TempDir::new("detect");
        std::fs::write(temp.dir(".claude").join("settings.json"), "{}").unwrap();
        std::fs::write(
            temp.dir(".claude-profiles/Personal").join(".claude.json"),
            "{}",
        )
        .unwrap();
        temp.dir(".claude-profiles/spare/projects");
        temp.dir(".claude-profiles/not-an-account");
        std::fs::write(temp.0.join(".claude-profiles").join("stray.txt"), "x").unwrap();
        let accounts = detect(Some(&temp.0), None, &[]);
        assert_eq!(names(&accounts), ["Default", "Personal", "spare"]);
        assert_eq!(accounts[0].config_dir, temp.0.join(".claude"));
        assert!(accounts.iter().all(|account| !account.custom));
    }

    #[test]
    fn a_fresh_machine_still_gets_the_default_account() {
        let temp = TempDir::new("fresh");
        assert_eq!(
            detect(Some(&temp.0), None, &[]),
            [Account {
                name: "Default".to_string(),
                config_dir: temp.0.join(".claude"),
                custom: false
            }]
        );
        assert_eq!(detect(None, None, &[]), []);
    }

    #[cfg(windows)]
    #[test]
    fn the_environment_folder_and_custom_folders_join_once_without_duplicates() {
        let temp = TempDir::new("join");
        temp.dir(".claude/projects");
        let work = temp.dir("work/claude-work");
        let accounts = detect(
            Some(&temp.0),
            Some(&temp.0.join(".CLAUDE")),
            &[work.clone(), work.clone(), temp.0.join(".claude")],
        );
        assert_eq!(names(&accounts), ["Default", "claude-work"]);
        assert!(!accounts[0].custom);
        assert!(accounts[1].custom);
        assert_eq!(accounts[1].config_dir, work);
    }

    #[test]
    fn an_account_is_found_by_name_or_folder_and_ambiguity_is_refused() {
        let temp = TempDir::new("find");
        temp.dir(".claude/projects");
        let first = temp.dir("a/shared");
        let second = temp.dir("b/shared");
        let accounts = detect(Some(&temp.0), None, &[first.clone(), second.clone()]);
        assert_eq!(find(&accounts, "default").unwrap().name, "Default");
        assert_eq!(
            find(&accounts, second.to_str().unwrap())
                .unwrap()
                .config_dir,
            second
        );
        let ambiguous = find(&accounts, "SHARED").unwrap_err();
        assert!(ambiguous.contains("matches 2 accounts"), "{ambiguous}");
        let unknown = find(&accounts, "nobody").unwrap_err();
        assert!(unknown.contains("known accounts: Default, shared, shared"));
    }

    #[cfg(unix)]
    #[test]
    fn a_unix_transcript_path_names_its_account_and_folder_case_matters() {
        assert_eq!(
            name_from_transcript("/home/x/.claude-profiles/Personal/projects/-work/abc.jsonl"),
            Some("Personal".to_string())
        );
        assert!(!same_dir(
            Path::new("/home/x/.claude"),
            Path::new("/home/x/.Claude")
        ));
        assert!(same_dir(
            Path::new("/home/x/.claude/"),
            Path::new("/home/x/.claude")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn the_account_of_a_transcript_comes_from_the_projects_folder_it_lives_under() {
        let name = |path: &str| name_from_transcript(path);
        assert_eq!(
            name(r"C:\Users\x\.claude-profiles\Personal\projects\C--work\abc.jsonl"),
            Some("Personal".to_string())
        );
        assert_eq!(
            name(r"C:\Users\x\.claude\Projects\C--work\abc.jsonl"),
            Some("Default".to_string())
        );
        assert_eq!(
            name(r"C:\projects\.claude-profiles\Client\projects\p\s.jsonl"),
            Some("Client".to_string())
        );
        assert_eq!(name(r"C:\Users\x\.codex\sessions\2026\abc.jsonl"), None);
        assert_eq!(name(r"C:\Users\x\projects\abc.jsonl"), None);
        assert_eq!(name("abc.jsonl"), None);
    }

    #[test]
    fn the_usage_cache_sits_beside_the_default_folder_and_inside_every_other() {
        let temp = TempDir::new("cache");
        let default = Account::new(temp.0.join(".claude"), false);
        assert_eq!(default.claude_json(), temp.0.join(".claude/.claude.json"));
        std::fs::write(temp.0.join(".claude.json"), "{}").unwrap();
        assert_eq!(default.claude_json(), temp.0.join(".claude.json"));
        let profile = Account::new(temp.0.join(".claude-profiles/spare"), false);
        assert_eq!(
            profile.claude_json(),
            temp.0.join(".claude-profiles/spare/.claude.json")
        );
        assert_eq!(
            profile.settings_path(),
            temp.0.join(".claude-profiles/spare/settings.json")
        );
        assert_eq!(
            profile.projects_dir(),
            temp.0.join(".claude-profiles/spare/projects")
        );
    }

    #[test]
    fn custom_accounts_are_added_once_and_only_those_can_be_removed() {
        let temp = TempDir::new("custom");
        let home = temp.dir("home");
        temp.dir(".claude/projects");
        let work = temp.dir("work/extra");
        let known = detect(Some(&temp.0), None, &[]);
        assert!(add_custom(&home, &known, &temp.0.join("missing")).is_err());
        add_custom(&home, &known, &work).unwrap();
        let listed = detect(Some(&temp.0), None, &read_custom(&home).unwrap());
        assert_eq!(names(&listed), ["Default", "extra"]);
        assert!(listed[1].custom);
        assert!(
            add_custom(&home, &listed, &work)
                .unwrap_err()
                .contains("already an account")
        );
        assert!(
            remove_custom(&home, &temp.0.join(".claude"))
                .unwrap_err()
                .contains("cannot be removed")
        );
        remove_custom(&home, &work).unwrap();
        assert_eq!(read_custom(&home).unwrap(), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_damaged_accounts_file_is_reported_and_never_overwritten() {
        let temp = TempDir::new("damaged");
        let home = temp.dir("home");
        let work = temp.dir("work");
        std::fs::write(home.join(ACCOUNTS_FILE), "{not json").unwrap();
        assert!(add_custom(&home, &[], &work).is_err());
        assert!(remove_custom(&home, &work).is_err());
        assert_eq!(
            std::fs::read_to_string(home.join(ACCOUNTS_FILE)).unwrap(),
            "{not json"
        );
    }
}
