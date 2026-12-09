use crate::installer::{Paths, is_same_file};
use beacon_core::accounts::{self, Account};
use beacon_core::{AccountUsage, home_dir, read_cache};
use serde::Serialize;
use std::path::PathBuf;

#[derive(Debug, Serialize)]
pub struct AccountView {
    #[serde(flatten)]
    pub account: Account,
    pub settings_path: PathBuf,
    pub shared_with: Option<String>,
    pub usage: Option<AccountUsage>,
}

pub fn claude_paths(settings: Option<PathBuf>, account: Option<&str>) -> Result<Paths, String> {
    let home =
        home_dir().ok_or("cannot locate the Beacon home: set BEACON_HOME or LOCALAPPDATA")?;
    Paths::resolve(match account {
        Some(account) => Some(accounts::find(&accounts::list(&home), account)?.settings_path()),
        None => settings,
    })
}

pub fn shared_settings(accounts: &[Account]) -> Vec<Option<String>> {
    accounts
        .iter()
        .enumerate()
        .map(|(index, account)| {
            accounts[..index]
                .iter()
                .find(|earlier| is_same_file(&earlier.settings_path(), &account.settings_path()))
                .map(|earlier| earlier.name.clone())
        })
        .collect()
}

pub fn views(accounts: Vec<Account>) -> Vec<AccountView> {
    shared_settings(&accounts)
        .into_iter()
        .zip(accounts)
        .map(|(shared_with, account)| AccountView {
            settings_path: account.settings_path(),
            usage: read_cache(&account.claude_json()),
            shared_with,
            account,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn account(dir: &Path) -> Account {
        accounts::detect(None, None, &[dir.to_path_buf()]).remove(0)
    }

    #[test]
    fn accounts_sharing_one_settings_file_are_linked_to_the_first() {
        let root = std::env::temp_dir().join(format!("beacon-linked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dirs = ["one", "two", "three"].map(|name| root.join(name));
        for dir in &dirs {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(dirs[0].join("settings.json"), "{}").unwrap();
        std::fs::hard_link(dirs[0].join("settings.json"), dirs[1].join("settings.json")).unwrap();
        std::fs::write(dirs[2].join("settings.json"), "{}").unwrap();
        let listed: Vec<Account> = dirs.iter().map(|dir| account(dir)).collect();
        assert_eq!(
            shared_settings(&listed),
            [None, Some("one".to_string()), None]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_missing_settings_file_links_nothing_and_the_view_carries_the_cache() {
        let root = std::env::temp_dir().join(format!("beacon-views-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (first, second) = (root.join("first"), root.join("second"));
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        std::fs::write(
            first.join(".claude.json"),
            r#"{"cachedUsageUtilization":{"fetchedAtMs":5,"utilization":{"five_hour":{"utilization":40,"resets_at":null},"seven_day":null}}}"#,
        )
        .unwrap();
        let views = views(vec![account(&first), account(&second)]);
        assert_eq!(
            views[0].usage.as_ref().unwrap().five_hour_percent,
            Some(40.0)
        );
        assert_eq!(views[0].shared_with, None);
        assert_eq!(views[1].usage, None);
        assert_eq!(views[1].shared_with, None);
        assert_eq!(views[1].settings_path, second.join("settings.json"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
