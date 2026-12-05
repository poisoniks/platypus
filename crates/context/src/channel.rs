//! The release channel an install follows: `stable` (the default) or `beta`.
//!
//! Every release lands on beta; stable moves only when a beta build is promoted.
//! The channel decides which `/api/version` field the boot update check compares
//! against, which signed bundle `install` and `update` download, and the channel
//! slot of the client header. Resolution: `IMPECCABLE_CHANNEL`, then `"channel"`
//! in `~/.impeccable/config.json`, then stable. Anything but `beta` or `stable`
//! reads as stable, so a typo never moves anyone onto beta.

use crate::jsp;
use crate::util::Env;
use serde_json::{Map, Value};
use std::time::Duration;

const LOCK_WAIT_MS: u128 = 3_000;
const LOCK_STALE_MS: u128 = 30_000;

#[derive(Debug, PartialEq)]
pub enum Recorded {
    Written,
    Kept,
}

#[derive(Debug)]
pub enum RecordError {
    Unreadable(String),
    Write(String),
}

impl std::fmt::Display for RecordError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RecordError::Unreadable(e) | RecordError::Write(e) => f.write_str(e),
        }
    }
}

pub fn user_config_path(env: &Env) -> String {
    jsp::join(&[&crate::util::homedir(env), ".impeccable", "config.json"])
}

fn unique_suffix() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}-{}", std::process::id(), n, t)
}

struct LockGuard(String);

impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn lock(path: &str) -> Option<LockGuard> {
    let lock = format!("{}.lock", path);
    let start = std::time::Instant::now();
    loop {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(_) => return Some(LockGuard(lock)),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::AlreadyExists | std::io::ErrorKind::PermissionDenied
                ) =>
            {
                if start.elapsed().as_millis() > LOCK_WAIT_MS {
                    return None;
                }
                let stale = std::fs::metadata(&lock)
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age.as_millis() > LOCK_STALE_MS);
                if stale && std::fs::remove_file(&lock).is_ok() {
                    continue;
                }
                std::thread::sleep(Duration::from_millis(15));
            }
            Err(_) => return None,
        }
    }
}

fn write_target(path: &str) -> String {
    let p = std::path::Path::new(path);
    if !std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()) {
        return path.to_string();
    }
    std::fs::canonicalize(p)
        .ok()
        .or_else(|| std::fs::read_link(p).ok().map(|t| p.parent().map_or(t.clone(), |d| d.join(&t))))
        .map_or_else(|| path.to_string(), |t| t.to_string_lossy().into_owned())
}

fn replace_file(path: &str, contents: &str) -> std::io::Result<()> {
    let temp = format!("{}.tmp-{}", path, unique_suffix());
    if let Err(e) = std::fs::write(&temp, contents) {
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    let mut attempt = 0;
    loop {
        match std::fs::rename(&temp, path) {
            Ok(()) => return Ok(()),
            Err(e) if attempt >= 19 => {
                let _ = std::fs::remove_file(&temp);
                return Err(e);
            }
            Err(_) => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

pub fn update_user_config(
    env: &Env,
    change: impl FnOnce(&mut Map<String, Value>) -> bool,
) -> Result<Recorded, RecordError> {
    let path = user_config_path(env);
    let dir = jsp::join(&[&crate::util::homedir(env), ".impeccable"]);
    let write_err = |e: std::io::Error| RecordError::Write(format!("{}: {}", path, e));
    std::fs::create_dir_all(&dir).map_err(write_err)?;
    let target = write_target(&path);
    let _guard =
        lock(&target).ok_or_else(|| RecordError::Write(format!("{}: another process is writing it", path)))?;
    let mut m = match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => {
            return Err(RecordError::Unreadable(format!(
                "{} could not be read ({})",
                impeccable_common::jsp::to_posix(&path),
                e
            )))
        }
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(m)) => m,
            Ok(_) => {
                return Err(RecordError::Unreadable(format!(
                    "{} is not a JSON object",
                    impeccable_common::jsp::to_posix(&path)
                )))
            }
            Err(e) => {
                return Err(RecordError::Unreadable(format!(
                    "{} is not valid JSON ({})",
                    impeccable_common::jsp::to_posix(&path),
                    e
                )))
            }
        },
    };
    if !change(&mut m) {
        return Ok(Recorded::Kept);
    }
    replace_file(&target, &format!("{}\n", crate::util::json_pretty(&Value::Object(m))))
        .map_err(write_err)?;
    Ok(Recorded::Written)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Beta,
}

impl Channel {
    /// `stable` or `beta`, exactly; nothing else parses.
    pub fn parse(value: &str) -> Option<Channel> {
        match value {
            "stable" => Some(Channel::Stable),
            "beta" => Some(Channel::Beta),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
        }
    }
}

/// The channel saved in the user config, when it holds a valid one.
pub fn saved(env: &Env) -> Option<Channel> {
    let text = crate::util::safe_read(&user_config_path(env))?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value.get("channel").and_then(Value::as_str).and_then(Channel::parse)
}

/// The channel this process follows.
pub fn resolve(env: &Env) -> Channel {
    if let Some(c) = env.get("IMPECCABLE_CHANNEL").filter(|v| !v.is_empty()) {
        return Channel::parse(c).unwrap_or(Channel::Stable);
    }
    saved(env).unwrap_or(Channel::Stable)
}

/// Saves `"channel"` in the user config, keeping its other keys, under the user
/// config lock.
pub fn save(env: &Env, channel: Channel) -> Result<Recorded, RecordError> {
    update_user_config(env, |m| {
        if m.get("channel").and_then(Value::as_str) == Some(channel.as_str()) {
            return false;
        }
        m.insert("channel".into(), Value::String(channel.as_str().into()));
        true
    })
}

/// The version `/api/version` names for `channel`: `skills` for stable; `beta`
/// for beta, falling back to `skills` when the field is missing or not a string.
pub fn version_field(data: &Value, channel: Channel) -> Option<String> {
    let field = |name: &str| {
        data.get(name)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    match channel {
        Channel::Stable => field("skills"),
        Channel::Beta => field("beta").or_else(|| field("skills")),
    }
}

/// The query the bundle resolver adds for `channel`: none for stable.
pub fn bundle_query(channel: Channel) -> &'static str {
    match channel {
        Channel::Stable => "",
        Channel::Beta => "?channel=beta",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct TempHome(std::path::PathBuf);
    impl TempHome {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }
    impl Drop for TempHome {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn temp_home(name: &str) -> TempHome {
        let dir = std::env::temp_dir().join(format!("impeccable-channel-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempHome(dir)
    }

    fn env_with_home(home: &std::path::Path, extra: &[(&str, &str)]) -> Env {
        let mut env = Env::new();
        env.insert("HOME".into(), home.to_string_lossy().into_owned());
        env.insert("USERPROFILE".into(), home.to_string_lossy().into_owned());
        for (k, v) in extra {
            env.insert((*k).into(), (*v).into());
        }
        env
    }

    #[test]
    fn parses_only_the_two_channels() {
        assert_eq!(Channel::parse("beta"), Some(Channel::Beta));
        assert_eq!(Channel::parse("stable"), Some(Channel::Stable));
        for bad in ["", "Beta", "latest", "nightly", " beta"] {
            assert_eq!(Channel::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn env_wins_then_config_then_stable() {
        let home = temp_home("resolve");
        assert_eq!(resolve(&env_with_home(home.path(), &[])), Channel::Stable);
        save(&env_with_home(home.path(), &[]), Channel::Beta).unwrap();
        assert_eq!(resolve(&env_with_home(home.path(), &[])), Channel::Beta);
        assert_eq!(resolve(&env_with_home(home.path(), &[("IMPECCABLE_CHANNEL", "stable")])), Channel::Stable);
        assert_eq!(resolve(&env_with_home(home.path(), &[("IMPECCABLE_CHANNEL", "nightly")])), Channel::Stable);
        assert_eq!(resolve(&env_with_home(home.path(), &[("IMPECCABLE_CHANNEL", "")])), Channel::Beta);
    }

    #[test]
    fn save_keeps_other_keys_and_reports_no_change() {
        let home = temp_home("keep");
        let cfg = home.path().join(".impeccable/config.json");
        std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        std::fs::write(&cfg, r#"{"telemetry": false, "polishAlign": true}"#).unwrap();
        let env = env_with_home(home.path(), &[]);
        assert!(matches!(save(&env, Channel::Beta), Ok(Recorded::Written)));
        assert!(matches!(save(&env, Channel::Beta), Ok(Recorded::Kept)));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(v, json!({"telemetry": false, "polishAlign": true, "channel": "beta"}));
        save(&env, Channel::Stable).unwrap();
        assert_eq!(saved(&env), Some(Channel::Stable));
    }

    #[test]
    fn save_refuses_an_unreadable_config() {
        let home = temp_home("unreadable");
        let cfg = home.path().join(".impeccable/config.json");
        std::fs::create_dir_all(cfg.parent().unwrap()).unwrap();
        std::fs::write(&cfg, "not json").unwrap();
        assert!(matches!(save(&env_with_home(home.path(), &[]), Channel::Beta), Err(RecordError::Unreadable(_))));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "not json");
    }

    #[test]
    fn version_field_falls_back_to_stable() {
        let both = json!({"skills": "4.14.0", "beta": "4.14.2"});
        assert_eq!(version_field(&both, Channel::Stable).as_deref(), Some("4.14.0"));
        assert_eq!(version_field(&both, Channel::Beta).as_deref(), Some("4.14.2"));
        for no_beta in [json!({"skills": "4.14.0"}), json!({"skills": "4.14.0", "beta": 7}), json!({"skills": "4.14.0", "beta": ""})] {
            assert_eq!(version_field(&no_beta, Channel::Beta).as_deref(), Some("4.14.0"), "{no_beta}");
        }
        assert_eq!(version_field(&json!({}), Channel::Beta), None);
    }

    #[test]
    fn stable_bundle_request_carries_no_query() {
        assert_eq!(bundle_query(Channel::Stable), "");
        assert_eq!(bundle_query(Channel::Beta), "?channel=beta");
    }
}
