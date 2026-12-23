use crate::away::{CREATE_NO_WINDOW, curl_path};
use std::os::windows::process::CommandExt;
use std::process::Command;

const LATEST: &str = "https://github.com/Project-Graphite/beacon/releases/latest";

fn numbers(version: &str) -> Option<Vec<u64>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

fn newer_than(current: &str, address: &str) -> Result<Option<String>, String> {
    let latest = address
        .trim()
        .rsplit_once("/tag/v")
        .map(|(_, version)| version)
        .filter(|version| numbers(version).is_some())
        .ok_or("GitHub did not say which version is the newest")?;
    Ok((numbers(latest) > numbers(current)).then(|| latest.to_string()))
}

fn find() -> Result<Option<String>, String> {
    let answer = Command::new(curl_path())
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--max-time",
            "20",
            "--output",
            "NUL",
            "--write-out",
            "%{redirect_url}",
            LATEST,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|error| format!("cannot start curl.exe: {error}"))?;
    if !answer.status.success() {
        return Err(format!(
            "GitHub is out of reach: {}",
            String::from_utf8_lossy(&answer.stderr).trim()
        ));
    }
    newer_than(
        env!("CARGO_PKG_VERSION"),
        &String::from_utf8_lossy(&answer.stdout),
    )
}

#[tauri::command]
pub async fn find_update() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(find)
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
pub async fn open_update() -> Result<(), String> {
    Command::new("explorer.exe")
        .arg(LATEST)
        .spawn()
        .map(drop)
        .map_err(|error| format!("cannot open the download page: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_an_update() {
        let at = |version: &str| {
            format!("https://github.com/Project-Graphite/beacon/releases/tag/v{version}")
        };
        for (latest, found) in [
            ("0.2.4", Some("0.2.4")),
            ("0.10.0", Some("0.10.0")),
            ("0.2.3", None),
            ("0.1.9", None),
        ] {
            assert_eq!(
                newer_than("0.2.3", &at(latest)).unwrap().as_deref(),
                found,
                "{latest}"
            );
        }
        for unclear in ["", "https://github.com/login", &at("next")] {
            assert!(newer_than("0.2.3", unclear).is_err(), "{unclear}");
        }
    }
}
