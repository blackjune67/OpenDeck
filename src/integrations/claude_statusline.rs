//! Claude Code status-line usage integration.

use crate::util::now;
use anyhow::{Context, Result};
use serde_json::{json, Value};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::NamedTempFile;

pub mod connection;

pub fn config_dir(home: &Path) -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".claude"))
}

// Keep the original location for the default profile. Separate custom profiles
// so two Claude installations do not overwrite one another's allowances.
pub fn cache_path(home: &Path) -> PathBuf {
    let dir = config_dir(home);
    if dir == home.join(".claude") {
        home.join(".cache/d200/claude_status.json")
    } else {
        dir.join(".opendeck-usage.json")
    }
}

fn percentage(window: &Value) -> Option<f64> {
    crate::util::number(&window["used_percentage"])
        .or_else(|| crate::util::number(&window["utilization"]))
        .filter(|n| (0.0..=100.0).contains(n))
}

fn window(value: &Value) -> Option<Value> {
    Some(json!({
        "used_percentage": percentage(value)?,
        "resets_at": value.get("resets_at").filter(|v| crate::limits::timestamp(v).is_some()),
    }))
}

fn snapshot(input: &Value, checked_at: i64) -> Option<Value> {
    let limits = input.get("rate_limits")?;
    let five = window(&limits["five_hour"]);
    let week = window(&limits["seven_day"]);
    (five.is_some() || week.is_some()).then(|| {
        json!({
            "checked_at": checked_at,
            "rate_limits": {
                "five_hour": five.unwrap_or(Value::Null),
                "seven_day": week.unwrap_or(Value::Null),
            }
        })
    })
}

fn write_snapshot(path: &Path, value: &Value) -> Result<()> {
    let dir = path.parent().context("missing cache directory")?;
    fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    let mut temp = NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut temp, value)?;
    temp.persist(path)?;
    Ok(())
}

// Never use a window past its reset, even if the other window is still valid.
pub fn current(path: &Path, at: i64) -> Value {
    let cached = crate::util::read(path);
    let checked = cached["checked_at"].as_i64().or_else(|| {
        let modified = fs::metadata(path).ok()?.modified().ok()?;
        Some(chrono::DateTime::<chrono::Utc>::from(modified).timestamp())
    });
    let Some(checked) = checked.filter(|t| *t <= at && *t >= at - 3600) else {
        return Value::Null;
    };
    let mut cached = cached;
    for key in ["five_hour", "seven_day"] {
        if crate::limits::timestamp(&cached["rate_limits"][key]["resets_at"])
            .is_some_and(|t| t <= at)
        {
            cached["rate_limits"][key] = Value::Null;
        }
    }
    snapshot(&cached, checked).unwrap_or_default()
}

fn text<'a>(input: &'a Value, path: &[&str]) -> &'a str {
    path.iter()
        .try_fold(input, |value, key| value.get(*key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn branch(cwd: &str) -> String {
    if cwd.is_empty() {
        return String::new();
    }
    Command::new("git")
        .args([
            "-C",
            cwd,
            "--no-optional-locks",
            "symbolic-ref",
            "--short",
            "HEAD",
        ])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn display(input: &Value) -> String {
    let cwd = text(input, &["workspace", "current_dir"]);
    let cwd = if cwd.is_empty() {
        text(input, &["cwd"])
    } else {
        cwd
    };
    let name = Path::new(cwd)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(cwd);
    let model = text(input, &["model", "display_name"]);
    let used = input["context_window"]["used_percentage"].as_f64();
    let branch = branch(cwd);
    let mut parts = Vec::new();
    if !name.is_empty() {
        parts.push(format!("\x1b[36m{name}\x1b[0m"));
    }
    if !branch.is_empty() {
        parts.push(format!("\x1b[33m({branch})\x1b[0m"));
    }
    if !model.is_empty() {
        parts.push(format!("\x1b[32m{model}\x1b[0m"));
    }
    if let Some(used) = used {
        parts.push(format!("ctx:{used:.0}%"));
    }
    parts.join(" ")
}

pub fn run(home: PathBuf, passthrough: bool) -> Result<()> {
    let mut raw = Vec::new();
    io::stdin().read_to_end(&mut raw)?;
    let input: Value = serde_json::from_slice(&raw).unwrap_or_default();
    if let Some(snapshot) = snapshot(&input, now()) {
        // A cache failure must not break Claude's status line.
        let _ = write_snapshot(&cache_path(&home), &snapshot);
    }
    if passthrough {
        io::stdout().write_all(&raw)?;
    } else {
        println!("{}", display(&input));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn keeps_only_supported_usage_fields() {
        let input = json!({
            "session_id": "secret",
            "rate_limits": {
                "five_hour": {"used_percentage": 12.5, "resets_at": "2026-12-17T12:00:00Z"},
                "seven_day": {"utilization": 43.0, "resets_at": "2026-12-20T12:00:00Z"}
            }
        });
        let value = snapshot(&input, 123).unwrap();
        assert_eq!(value["checked_at"], 123);
        assert_eq!(value["rate_limits"]["five_hour"]["used_percentage"], 12.5);
        assert_eq!(value["rate_limits"]["seven_day"]["used_percentage"], 43.0);
        assert!(value.get("session_id").is_none());
    }

    #[test]
    fn missing_limits_do_not_erase_a_previous_cache() {
        assert!(snapshot(&json!({"model": {"display_name": "Sonnet"}}), 123).is_none());
    }

    #[test]
    fn expired_windows_are_ignored_independently_and_stale_data_is_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cache");
        let value = snapshot(
            &json!({"rate_limits":{
                "five_hour":{"used_percentage":30, "resets_at":5100},
                "seven_day":{"used_percentage":0, "resets_at":9900}
            }}),
            5000,
        )
        .unwrap();
        write_snapshot(&path, &value).unwrap();
        assert_eq!(current(&path, 5099), value);
        let partial = current(&path, 5100);
        assert!(partial["rate_limits"]["five_hour"].is_null());
        assert_eq!(partial["rate_limits"]["seven_day"]["used_percentage"], 0.0);
        assert!(current(&path, 8601).is_null());
        assert!(current(&path, 4999).is_null());
    }

    #[test]
    fn writes_private_cache_atomically() {
        let dir = tempfile::tempdir().unwrap();
        let value = snapshot(
            &json!({"rate_limits": {
                "five_hour": {"utilization": 25}, "seven_day": {"utilization": 50}
            }}),
            123,
        )
        .unwrap();
        let path = dir.path().join(".cache/d200/claude_status.json");
        write_snapshot(&path, &value).unwrap();
        let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved, value);
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
