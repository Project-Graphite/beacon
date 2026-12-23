use crate::doctor::{Check, Level};
use crate::settings::{self, Created, HELPER_FILE_NAME, TextFormat};
use crate::{Context, diff, version_numbers};
use beacon_core::{home_dir, now_ms, utc_timestamp};
use beacon_protocol::USER_HOME_ENV;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt::Write as _;
use std::io::{self, Write as _};
#[cfg(unix)]
use std::os::unix::fs::MetadataExt as _;
#[cfg(windows)]
use std::os::windows::fs::MetadataExt as _;
#[cfg(windows)]
use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, GetFileInformationByHandle,
};

const MANAGED_DIR: &str = if cfg!(windows) {
    r"C:\Program Files\ClaudeCode"
} else {
    "/etc/claude-code"
};
const CLI_FILE_NAME: &str = if cfg!(windows) {
    "beacon.exe"
} else {
    "beacon"
};
const MAX_BACKUPS_PER_KIND: usize = 10;
const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REGISTRY_NOTICE: &str = if cfg!(windows) {
    "the registry-delivered managed policy is not checked; if it sets allowManagedHooksOnly, Beacon cannot work"
} else {
    "the server-delivered managed policy is not checked; if it sets allowManagedHooksOnly, Beacon cannot work"
};

pub struct Paths {
    pub settings: PathBuf,
    pub home: PathBuf,
    pub helper_source: PathBuf,
    pub managed_dir: PathBuf,
}

impl Paths {
    pub fn resolve(settings: Option<PathBuf>) -> Result<Paths, String> {
        let from_env = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty());
        let settings = settings
            .or_else(|| {
                from_env("CLAUDE_CONFIG_DIR").map(|dir| PathBuf::from(dir).join("settings.json"))
            })
            .or_else(|| {
                from_env(USER_HOME_ENV)
                    .map(|profile| PathBuf::from(profile).join(".claude").join("settings.json"))
            })
            .ok_or("cannot locate the Claude Code settings: pass --settings <path>")?;
        Ok(Paths {
            settings: std::path::absolute(&settings)
                .context(format_args!("cannot resolve {}", settings.display()))?,
            home: home_dir().ok_or(crate::NO_BEACON_HOME)?,
            helper_source: std::env::current_exe()
                .context(format_args!("cannot locate the running {CLI_FILE_NAME}"))?
                .with_file_name(HELPER_FILE_NAME),
            managed_dir: PathBuf::from(MANAGED_DIR),
        })
    }

    pub fn helper(&self) -> PathBuf {
        self.bin().join(HELPER_FILE_NAME)
    }

    fn record(&self) -> PathBuf {
        self.home.join("install.json")
    }

    fn bin(&self) -> PathBuf {
        self.home.join("bin")
    }

    fn backups(&self) -> PathBuf {
        self.home.join("backups")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct InstallRecord {
    settings_path: PathBuf,
    existed_before: bool,
    backup_path: Option<PathBuf>,
    installed_copy_path: PathBuf,
    helper_path: PathBuf,
    created: Created,
    installed_at: String,
}

pub fn install(paths: &Paths, apply: bool) -> Result<String, String> {
    if !paths.helper_source.is_file() {
        return Err(format!(
            "the helper was not found next to {CLI_FILE_NAME}: {}",
            paths.helper_source.display()
        ));
    }
    let current = read_optional(&paths.settings)?;
    let (mut settings, format) = parsed(paths, current.as_deref())?;
    let helper = paths.helper();
    let helper_text = helper.to_str().ok_or_else(|| {
        format!(
            "the Beacon home is not valid Unicode: {}",
            paths.home.display()
        )
    })?;
    let hooks_disabled = settings.get("disableAllHooks") == Some(&Value::Bool(true));
    let original = settings.clone();
    settings::strip_beacon(&mut settings, |_| true);
    let created =
        settings::add_beacon(&mut settings, helper_text).context(paths.settings.display())?;
    let installed = match &current {
        Some(bytes) if settings::beacon_groups(&original) == settings::beacon_groups(&settings) => {
            bytes.clone()
        }
        _ => format.write(&settings),
    };
    let mut report = String::new();
    let _ = writeln!(
        report,
        "Settings: {}{}",
        paths.settings.display(),
        if current.is_none() {
            " (missing; it will be created)"
        } else {
            ""
        }
    );
    let _ = writeln!(report, "Helper:   {}", paths.helper_source.display());
    let _ = writeln!(report, "  copied to {}", helper.display());
    report.push_str(&changes(
        &paths.settings,
        current.as_deref(),
        Some(&installed),
    ));
    let mut warnings: Vec<String> = managed_policy_findings(&paths.managed_dir)
        .into_iter()
        .map(|(_, finding)| finding)
        .collect();
    if hooks_disabled {
        warnings.insert(
            0,
            "disableAllHooks is true in this file, so no hook runs, Beacon's included".to_string(),
        );
    }
    warnings.push(REGISTRY_NOTICE.to_string());
    for warning in warnings {
        let _ = writeln!(report, "Warning: {warning}");
    }
    if !apply {
        report.push_str("Nothing was changed. Run again with --yes to install.\n");
        return Ok(report);
    }
    let previous = read_record(paths)?;
    let previous_copy = previous
        .as_ref()
        .map(|record| record.installed_copy_path.clone());
    std::fs::create_dir_all(paths.backups()).context("cannot create the backups directory")?;
    install_helper(&paths.helper_source, &helper)?;
    let (existed_before, backup_path, created, restore_point_written) = match previous {
        Some(previous) if std::fs::read(&previous.installed_copy_path).ok() == current => (
            previous.existed_before,
            previous.backup_path,
            previous.created,
            false,
        ),
        Some(_) if settings::has_beacon(&original) => (true, None, created, false),
        None if current.as_ref() == Some(&installed) => (true, None, created, false),
        _ => {
            let backup_path = match &current {
                Some(bytes) => {
                    let path = unused_backup(&paths.backups(), ".json");
                    write_file(&path, bytes)?;
                    Some(path)
                }
                None => None,
            };
            (current.is_some(), backup_path, created, true)
        }
    };
    if current.as_ref() != Some(&installed) {
        if !restore_point_written && let Some(bytes) = &current {
            write_file(
                &unused_backup(&paths.backups(), ".before-install.json"),
                bytes,
            )?;
            prune_backups(&paths.backups(), ".before-install.json", &[]);
        }
        write_atomic(&paths.settings, &installed)?;
    }
    let installed_copy_path = match previous_copy {
        Some(path) if std::fs::read(&path).ok().as_ref() == Some(&installed) => path,
        _ => {
            let path = unused_backup(&paths.backups(), ".installed.json");
            write_file(&path, &installed)?;
            path
        }
    };
    let record = InstallRecord {
        settings_path: paths.settings.clone(),
        existed_before,
        backup_path,
        installed_copy_path,
        helper_path: helper,
        created,
        installed_at: utc_timestamp(now_ms()),
    };
    let mut records = other_records(paths)?;
    records.push(record);
    write_atomic(
        &paths.record(),
        &serde_json::to_vec_pretty(&records).context("cannot encode install.json")?,
    )?;
    let referenced: Vec<Option<&Path>> = records
        .iter()
        .flat_map(|record| {
            [
                Some(record.installed_copy_path.as_path()),
                record.backup_path.as_deref(),
            ]
        })
        .collect();
    for kind in [".json", ".installed.json"] {
        prune_backups(&paths.backups(), kind, &referenced);
    }
    report.push_str("Installed.\n");
    Ok(report)
}

pub fn uninstall(paths: &Paths, apply: bool) -> Result<String, String> {
    let record = read_record(paths)?;
    let others = other_records(paths)?;
    let current = read_optional(&paths.settings)?;
    let restored = record.as_ref().and_then(|record| {
        let unchanged =
            current.is_some() && std::fs::read(&record.installed_copy_path).ok() == current;
        match (unchanged, &record.backup_path) {
            (false, _) => None,
            (true, _) if !record.existed_before => Some(None),
            (true, Some(backup)) => std::fs::read(backup).ok().map(Some),
            (true, None) => None,
        }
    });
    let target = match (restored, &current) {
        (Some(original), _) => original,
        (None, Some(bytes)) => {
            let (mut settings, format) = parsed(paths, Some(bytes))?;
            let before = settings.clone();
            let created = record
                .as_ref()
                .map(|record| record.created.clone())
                .unwrap_or_default();
            settings::strip_beacon(&mut settings, |container| created.includes(container));
            Some(if settings == before {
                bytes.clone()
            } else {
                format.write(&settings)
            })
        }
        (None, None) => None,
    };
    let helper = paths.helper();
    let settings_change = target != current;
    let remove_helper = others.is_empty() && helper.exists();
    if record.is_none() && !settings_change && !remove_helper {
        return Ok(format!(
            "Beacon is not installed for {}: nothing to do.\n",
            paths.settings.display()
        ));
    }
    let mut report = format!("Settings: {}\n", paths.settings.display());
    report.push_str(&changes(
        &paths.settings,
        current.as_deref(),
        target.as_deref(),
    ));
    if remove_helper {
        let _ = writeln!(report, "Helper:   {} will be deleted", helper.display());
    }
    if record.is_some() {
        let _ = writeln!(
            report,
            "Record:   {} will be {}",
            paths.record().display(),
            if others.is_empty() {
                "deleted"
            } else {
                "updated"
            }
        );
    }
    if !apply {
        report.push_str("Nothing was changed. Run again with --yes to uninstall.\n");
        return Ok(report);
    }
    if settings_change {
        if let Some(bytes) = &current {
            std::fs::create_dir_all(paths.backups())
                .context("cannot create the backups directory")?;
            write_file(
                &unused_backup(&paths.backups(), ".before-uninstall.json"),
                bytes,
            )?;
            prune_backups(&paths.backups(), ".before-uninstall.json", &[]);
        }
        match &target {
            Some(bytes) => write_atomic(&paths.settings, bytes)?,
            None => std::fs::remove_file(&paths.settings)
                .context(format_args!("cannot delete {}", paths.settings.display()))?,
        }
    }
    if others.is_empty() {
        remove_retired_helpers(&paths.bin());
        remove_if_present(&helper_version(&helper))?;
        match std::fs::remove_file(&helper) {
            Err(failure) if failure.kind() != io::ErrorKind::NotFound => {
                retire_helper(&helper, failure)?
            }
            _ => {}
        }
        remove_if_present(&paths.record())?;
    } else if record.is_some() {
        write_atomic(
            &paths.record(),
            &serde_json::to_vec_pretty(&others).context("cannot encode install.json")?,
        )?;
    }
    report.push_str("Uninstalled.\n");
    Ok(report)
}

pub fn refresh_accounts(
    default: &Paths,
    apply: bool,
) -> Result<Vec<Result<String, String>>, String> {
    Ok(read_records(default)?
        .into_iter()
        .filter(|record| record.settings_path.is_file())
        .map(|record| {
            install(
                &Paths {
                    settings: record.settings_path,
                    home: default.home.clone(),
                    helper_source: default.helper_source.clone(),
                    managed_dir: default.managed_dir.clone(),
                },
                apply,
            )
        })
        .collect())
}

pub fn uninstall_accounts(
    default: &Paths,
    apply: bool,
) -> Result<Vec<Result<String, String>>, String> {
    Ok(other_records(default)?
        .into_iter()
        .map(|record| record.settings_path)
        .chain([default.settings.clone()])
        .map(|settings| {
            uninstall(
                &Paths {
                    settings,
                    home: default.home.clone(),
                    helper_source: default.helper_source.clone(),
                    managed_dir: default.managed_dir.clone(),
                },
                apply,
            )
        })
        .collect())
}

fn parsed(paths: &Paths, bytes: Option<&[u8]>) -> Result<(Map<String, Value>, TextFormat), String> {
    match bytes {
        Some(bytes) => settings::parse(bytes)
            .map_err(|error| format!("refusing to touch {}: {error}", paths.settings.display())),
        None => Ok((Map::new(), TextFormat::default())),
    }
}

pub(crate) fn changes(path: &Path, before: Option<&[u8]>, after: Option<&[u8]>) -> String {
    let label = path.display().to_string();
    match (before, after) {
        (Some(_), None) => {
            format!("{label} will be deleted: it did not exist before Beacon was installed.\n")
        }
        _ => {
            let text = |bytes: Option<&[u8]>| {
                String::from_utf8_lossy(bytes.unwrap_or_default()).into_owned()
            };
            let diff = diff::unified(&text(before), &text(after), &label, &label);
            if diff.is_empty() {
                "No change to the settings file.\n".to_string()
            } else {
                diff
            }
        }
    }
}

pub fn managed_policy_findings(managed_dir: &Path) -> Vec<Check> {
    let mut drop_ins: Vec<PathBuf> = std::fs::read_dir(managed_dir.join("managed-settings.d"))
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        })
        .collect();
    drop_ins.sort();
    std::iter::once(managed_dir.join("managed-settings.json"))
        .chain(drop_ins)
        .filter_map(|path| match std::fs::read(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => Some((
                Level::Fail,
                format!(
                    "{} could not be read ({error}); if it sets allowManagedHooksOnly, Beacon cannot work",
                    path.display()
                ),
            )),
            Ok(bytes) => match serde_json::from_slice::<Value>(
                bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes),
            ) {
                Err(error) => Some((
                    Level::Warn,
                    format!(
                        "{} could not be parsed ({error}); if it sets allowManagedHooksOnly, Beacon cannot work",
                        path.display()
                    ),
                )),
                Ok(policy) => policy
                    .get("allowManagedHooksOnly")
                    .filter(|value| **value == Value::Bool(true))
                    .map(|_| {
                        (
                            Level::Fail,
                            format!(
                                "{} sets allowManagedHooksOnly: Beacon cannot work under that policy",
                                path.display()
                            ),
                        )
                    }),
            },
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RecordFile {
    One(InstallRecord),
    Many(Vec<InstallRecord>),
}

fn read_records(paths: &Paths) -> Result<Vec<InstallRecord>, String> {
    Ok(read_optional(&paths.record())?
        .map(|bytes| serde_json::from_slice(&bytes).context(paths.record().display()))
        .transpose()?
        .map_or_else(Vec::new, |file| match file {
            RecordFile::One(record) => vec![record],
            RecordFile::Many(records) => records,
        }))
}

fn read_record(paths: &Paths) -> Result<Option<InstallRecord>, String> {
    Ok(read_records(paths)?
        .into_iter()
        .find(|record| same_path(&record.settings_path, &paths.settings)))
}

fn other_records(paths: &Paths) -> Result<Vec<InstallRecord>, String> {
    let mut records = read_records(paths)?;
    records.retain(|record| !same_path(&record.settings_path, &paths.settings));
    Ok(records)
}

pub(crate) fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).context(format_args!("cannot write {}", path.display()))
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)
            .context(format_args!("cannot create {}", parent.display()))?;
    }
    if is_linked(path) {
        return write_synced(path, bytes);
    }
    let mut staged = path.as_os_str().to_owned();
    staged.push(".beacon.tmp");
    write_synced(Path::new(&staged), bytes)?;
    #[cfg(unix)]
    if let Ok(metadata) = std::fs::metadata(path) {
        std::fs::set_permissions(&staged, metadata.permissions()).context(format_args!(
            "cannot keep the permissions of {}",
            path.display()
        ))?;
    }
    std::fs::rename(&staged, path).context(format_args!("cannot replace {}", path.display()))
}

#[cfg(unix)]
fn is_linked(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .is_ok_and(|metadata| metadata.is_symlink() || metadata.nlink() > 1)
}

#[cfg(unix)]
fn file_identity(path: &Path) -> Option<(u64, u64)> {
    let metadata = std::fs::metadata(path).ok()?;
    Some((metadata.dev(), metadata.ino()))
}

#[cfg(windows)]
fn is_linked(path: &Path) -> bool {
    if std::fs::symlink_metadata(path)
        .is_ok_and(|metadata| metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0)
    {
        return true;
    }
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    unsafe {
        GetFileInformationByHandle(file.as_raw_handle(), &mut info) != 0 && info.nNumberOfLinks > 1
    }
}

#[cfg(windows)]
fn file_identity(path: &Path) -> Option<(u32, u64)> {
    let file = std::fs::File::open(path).ok()?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    (unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } != 0).then(|| {
        (
            info.dwVolumeSerialNumber,
            u64::from(info.nFileIndexHigh) << 32 | u64::from(info.nFileIndexLow),
        )
    })
}

pub fn is_same_file(left: &Path, right: &Path) -> bool {
    file_identity(left).is_some_and(|identity| Some(identity) == file_identity(right))
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::File::create(path)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            file.sync_all()
        })
        .context(format_args!("cannot write {}", path.display()))
}

pub(crate) fn helper_version(helper: &Path) -> PathBuf {
    helper.with_extension("version")
}

fn is_from_a_newer_beacon(helper: &Path) -> bool {
    helper.is_file()
        && std::fs::read_to_string(helper_version(helper))
            .is_ok_and(|version| version_numbers(&version) > version_numbers(VERSION))
}

pub(crate) fn install_helper(source: &Path, helper: &Path) -> Result<(), String> {
    if is_from_a_newer_beacon(helper) {
        return Ok(());
    }
    let directory = helper
        .parent()
        .ok_or("the helper needs a parent directory")?;
    std::fs::create_dir_all(directory).context("cannot create the helper directory")?;
    remove_retired_helpers(directory);
    let staged = helper.with_extension("exe.tmp");
    std::fs::copy(source, &staged).context(format_args!(
        "cannot copy the helper to {}",
        staged.display()
    ))?;
    if let Err(failure) = std::fs::rename(&staged, helper) {
        retire_helper(helper, failure)?;
        std::fs::rename(&staged, helper)
            .context(format_args!("cannot replace {}", helper.display()))?;
    }
    write_file(&helper_version(helper), VERSION.as_bytes())
}

fn retire_helper(helper: &Path, failure: io::Error) -> Result<(), String> {
    let stamp = backup_stamp();
    let mut retired = helper.with_file_name(format!("{HELPER_FILE_NAME}.{stamp}.old"));
    let mut attempt = 1;
    while retired.exists() {
        attempt += 1;
        retired = helper.with_file_name(format!("{HELPER_FILE_NAME}.{stamp}-{attempt}.old"));
    }
    std::fs::rename(helper, &retired).map_err(|error| {
        format!(
            "cannot replace or delete {} ({failure}), nor rename it to {} ({error})",
            helper.display(),
            retired.display()
        )
    })
}

fn remove_retired_helpers(bin: &Path) {
    let prefix = format!("{HELPER_FILE_NAME}.");
    for entry in std::fs::read_dir(bin).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(&prefix) && name.ends_with(".old") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub(crate) fn remove_if_present(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(format!("cannot delete {}: {error}", path.display()))
        }
        _ => Ok(()),
    }
}

fn same_path(recorded: &Path, settings: &Path) -> bool {
    let recorded = std::path::absolute(recorded).unwrap_or_else(|_| recorded.to_path_buf());
    if cfg!(windows) {
        recorded
            .as_os_str()
            .eq_ignore_ascii_case(settings.as_os_str())
    } else {
        recorded.as_os_str() == settings.as_os_str()
    }
}

pub(crate) fn unused_backup(directory: &Path, kind: &str) -> PathBuf {
    let stamp = backup_stamp();
    let mut path = directory.join(format!("settings-{stamp}{kind}"));
    let mut attempt = 1;
    while path.exists() {
        attempt += 1;
        path = directory.join(format!("settings-{stamp}-{attempt}{kind}"));
    }
    path
}

fn backup_order(stem: &str) -> (&str, u32) {
    match stem.rsplit_once('-') {
        Some((stamp, attempt)) if attempt.len() != 6 => (stamp, attempt.parse().unwrap_or(0)),
        _ => (stem, 0),
    }
}

pub(crate) fn prune_backups(directory: &Path, kind: &str, referenced: &[Option<&Path>]) {
    let mut backups: Vec<(String, PathBuf)> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let stem = name.strip_prefix("settings-")?.strip_suffix(kind)?;
            (!stem.contains('.')).then(|| (stem.to_string(), entry.path()))
        })
        .collect();
    backups.sort_by(|(left, _), (right, _)| backup_order(right).cmp(&backup_order(left)));
    for (_, path) in backups.into_iter().skip(MAX_BACKUPS_PER_KIND) {
        if !referenced.contains(&Some(path.as_path())) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn backup_stamp() -> String {
    let digits: String = utc_timestamp(now_ms())[..19]
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    format!("{}-{}", &digits[..8], &digits[8..])
}

#[cfg(test)]
mod tests;
