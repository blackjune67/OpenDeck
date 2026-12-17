//! User-approved Claude Code integration. HTTP callers never supply a command or path.
use super::{cache_path, config_dir, current};
use crate::util::{now, shell_quote};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tempfile::NamedTempFile;

static EDIT: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
struct Backup {
    original: Option<Value>,
    executable: PathBuf,
}

impl Backup {
    fn installed(&self) -> Result<Value> {
        let exe = shell_quote(
            self.executable
                .to_str()
                .context("invalid executable path")?,
        );
        let mut line = self
            .original
            .clone()
            .unwrap_or_else(|| json!({"type":"command"}));
        let command = if let Some(previous) = &self.original {
            let old = previous["command"]
                .as_str()
                .context("unsupported status line")?;
            ensure!(
                previous["type"] == "command"
                    && !old.trim().is_empty()
                    && !old.contains("--claude-statusline"),
                "unsupported status line"
            );
            // Preserve stdin, shell syntax, exit status and output. If the app
            // moves, the user's command still receives the original input.
            format!("if [ -x {exe} ]; then {exe} --claude-statusline-pass; else /bin/cat; fi | (\n{old}\n)")
        } else {
            format!("{exe} --claude-statusline")
        };
        line["command"] = command.into();
        Ok(line)
    }
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(meta.is_file(), "expected a regular file");
            Ok(Some(fs::read(path)?))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn stage(dir: &Path, data: &impl Serialize) -> Result<NamedTempFile> {
    let mut tmp = NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, data)?;
    tmp.as_file().sync_all()?;
    Ok(tmp)
}

pub fn handle(action: Option<&str>) -> Result<Value> {
    let home = PathBuf::from(env::var_os("HOME").context("missing home")?);
    let dir = config_dir(&home);
    ensure!(
        dir.is_absolute(),
        "Claude configuration directory must be absolute"
    );
    let _guard = EDIT.lock().unwrap_or_else(|e| e.into_inner());
    update(&dir, &cache_path(&home), &env::current_exe()?, action)
}

/// The executable's name before the agentdeck → opendeck rename.
const OLD_NAME: &str = "agentdeck";

/// At startup: if Claude Code's status line was linked to `agentdeck` and this
/// `opendeck` sits in the same folder, point the link at `opendeck`. Returns
/// whether anything changed. Never reachable from HTTP.
pub fn follow_rename() -> Result<bool> {
    let home = PathBuf::from(env::var_os("HOME").context("missing home")?);
    let dir = config_dir(&home);
    if !dir.is_absolute() {
        return Ok(false);
    }
    let _guard = EDIT.lock().unwrap_or_else(|e| e.into_inner());
    rename(&dir, &env::current_exe()?)
}

/// Rewrites the link only when both the backup and settings.json still hold
/// exactly what OpenDeck wrote for the old name (or, after an interrupted
/// rename, already for the new one). Anything the user changed is left alone.
/// The backup is written first; a rename cut short finishes on the next start.
fn rename(dir: &Path, exe: &Path) -> Result<bool> {
    if exe.file_name() != Some("opendeck".as_ref()) || !dir.try_exists()? {
        return Ok(false);
    }
    let old = exe.with_file_name(OLD_NAME);
    let settings = dir.join("settings.json");
    let backup = dir.join(".opendeck-statusline.json");
    let Some(saved) = read_file(&backup)? else {
        return Ok(false);
    };
    let b: Backup = serde_json::from_slice(&saved)?;
    let raw = read_file(&settings)?;
    let mut cfg: Value = serde_json::from_slice(raw.as_deref().unwrap_or(b"{}"))?;
    ensure!(cfg.is_object(), "invalid Claude settings");
    let line = cfg.get("statusLine").cloned();
    let at = |path: &Path| Backup {
        original: b.original.clone(),
        executable: path.into(),
    };
    let (line_old, line_new) = (
        line == Some(at(&old).installed()?),
        line == Some(at(exe).installed()?),
    );
    let (backup_old, backup_new) = (b.executable == old, b.executable == exe);
    if !(line_old || line_new) || !(backup_old || backup_new) || (line_new && backup_new) {
        return Ok(false);
    }
    if backup_old {
        let tmp = stage(dir, &at(exe))?;
        ensure!(
            read_file(&backup)?.as_deref() == Some(&saved[..]),
            "backup changed"
        );
        tmp.persist(&backup)?;
    }
    if line_old {
        cfg["statusLine"] = at(exe).installed()?;
        let tmp = stage(dir, &cfg)?;
        ensure!(read_file(&settings)? == raw, "Claude settings changed");
        tmp.persist(&settings)?;
    }
    Ok(true)
}

fn update(dir: &Path, cache: &Path, exe: &Path, action: Option<&str>) -> Result<Value> {
    if !dir.try_exists()? {
        ensure!(action.is_none(), "start Claude Code first");
        return Ok(json!({"state":"missing"}));
    }
    let settings = dir.join("settings.json");
    let backup = dir.join(".opendeck-statusline.json");
    let raw = read_file(&settings)?;
    let mut cfg: Value = serde_json::from_slice(raw.as_deref().unwrap_or(b"{}"))?;
    ensure!(cfg.is_object(), "invalid Claude settings");
    let line = cfg.get("statusLine").cloned();
    let saved = read_file(&backup)?;
    let previous: Option<Backup> = saved.as_deref().map(serde_json::from_slice).transpose()?;
    let state = match &previous {
        Some(b) if line == Some(b.installed()?) => {
            if b.executable == exe {
                "linked"
            } else {
                "moved"
            }
        }
        // Recovery after an interrupted install or removal.
        Some(b) if line == b.original => "detached",
        Some(_) => "conflict",
        None if line.as_ref().is_some_and(|v| {
            v["command"]
                .as_str()
                .is_some_and(|s| s.contains("--claude-statusline"))
        }) =>
        {
            "manual"
        }
        None => "off",
    };
    let Some(action) = action else {
        let mut result = json!({"state":state});
        if matches!(state, "linked" | "manual") {
            let usage = current(cache, now());
            result["checked"] = usage["checked_at"].clone();
            result["five"] = usage["rate_limits"]["five_hour"]["used_percentage"].clone();
            result["week"] = usage["rate_limits"]["seven_day"]["used_percentage"].clone();
            result["stale"] = json!(usage.is_null() && cache.is_file());
        }
        return Ok(result);
    };

    match (action, state) {
        ("connect", "off") => {
            let b = Backup {
                original: line,
                executable: exe.into(),
            };
            cfg["statusLine"] = b.installed()?;
            stage(dir, &b)?.persist_noclobber(&backup)?;
        }
        ("disconnect", "linked" | "moved" | "detached") => {
            if let Some(original) = previous.unwrap().original {
                cfg["statusLine"] = original;
            } else {
                cfg.as_object_mut().unwrap().remove("statusLine");
            }
        }
        ("connect", "linked") | ("disconnect", "off") => return update(dir, cache, exe, None),
        _ => anyhow::bail!("Claude settings changed"),
    }
    let tmp = stage(dir, &cfg)?;
    ensure!(read_file(&settings)? == raw, "Claude settings changed");
    if state != "detached" {
        tmp.persist(&settings)?;
    }
    if action == "disconnect" {
        if cache.try_exists()? {
            fs::remove_file(cache)?;
        }
        ensure!(read_file(&backup)? == saved, "backup changed");
        fs::remove_file(backup)?;
    }
    update(dir, cache, exe, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_binary_can_disconnect_and_foreign_edits_are_never_overwritten() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let cache = dir.join("cache");
        let file = dir.join("settings.json");
        let exe = dir.join("Sam's OpenDeck.app/Contents/MacOS/opendeck");
        let moved = dir.join("other app");
        let call = |exe: &Path, action| update(dir, &cache, exe, action);
        let original = json!({"statusLine":{"type":"command","command":"printf 'mine'"}});
        fs::write(&file, original.to_string()).unwrap();
        call(&exe, Some("connect")).unwrap();
        let installed = fs::read(&file).unwrap();
        let data: Value = serde_json::from_slice(&installed).unwrap();
        let output = std::process::Command::new("/bin/sh")
            .args(["-c", data["statusLine"]["command"].as_str().unwrap()])
            .output()
            .unwrap();
        assert_eq!(output.stdout, b"mine");
        assert_eq!(call(&moved, None).unwrap()["state"], "moved");
        let foreign =
            json!({"statusLine":{"type":"command","command":"printf 'changed'"}}).to_string();
        fs::write(&file, &foreign).unwrap();
        for action in ["connect", "disconnect"] {
            assert!(call(&moved, Some(action)).is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), foreign);
        }
        fs::write(&file, installed).unwrap();
        call(&moved, Some("disconnect")).unwrap();
        assert_eq!(crate::util::read(&file), original);
    }

    #[test]
    fn unsafe_or_unsupported_settings_are_left_untouched() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let file = dir.join("settings.json");
        for input in [
            "{",
            "[]",
            r#"{"statusLine":{"type":"unknown"}}"#,
            r#"{"statusLine":{"type":"command","command":"opendeck --claude-statusline"}}"#,
        ] {
            fs::write(&file, input).unwrap();
            assert!(update(
                dir,
                &dir.join("cache"),
                Path::new("/bin/app"),
                Some("connect")
            )
            .is_err());
            assert_eq!(fs::read_to_string(&file).unwrap(), input);
            assert!(!dir.join(".opendeck-statusline.json").exists());
        }
    }

    /// A link made by `agentdeck`, with `opendeck` now beside it.
    fn renamed_setup(original: Option<Value>) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let app = dir.join("Sam's OpenDeck/target/release");
        if let Some(o) = original {
            fs::write(dir.join("settings.json"), o.to_string()).unwrap();
        }
        update(
            &dir,
            &dir.join("cache"),
            &app.join("agentdeck"),
            Some("connect"),
        )
        .unwrap();
        (tmp, dir, app)
    }

    #[test]
    fn a_link_made_by_agentdeck_follows_opendeck_in_the_same_folder() {
        for original in [
            None,
            Some(json!({"statusLine":{"type":"command","command":"printf 'mine'"}})),
        ] {
            let (_tmp, dir, app) = renamed_setup(original.clone());
            let new = app.join("opendeck");
            let cache = dir.join("cache");
            assert_eq!(update(&dir, &cache, &new, None).unwrap()["state"], "moved");
            assert!(rename(&dir, &new).unwrap());
            assert_eq!(update(&dir, &cache, &new, None).unwrap()["state"], "linked");
            let cfg: Value =
                serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap())
                    .unwrap();
            let command = cfg["statusLine"]["command"].as_str().unwrap();
            assert!(
                command.contains("/opendeck'") && !command.contains("agentdeck"),
                "{command}"
            );
            assert!(
                !rename(&dir, &new).unwrap(),
                "a second start changes nothing"
            );
            // Disconnecting still restores what the user had before.
            update(&dir, &cache, &new, Some("disconnect")).unwrap();
            let back: Value =
                serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap())
                    .unwrap();
            assert_eq!(
                back.get("statusLine"),
                original.as_ref().map(|o| &o["statusLine"])
            );
        }
    }

    #[test]
    fn rename_leaves_other_folders_names_and_user_edits_alone() {
        let (_tmp, dir, app) = renamed_setup(None);
        let settings = dir.join("settings.json");
        let before = fs::read(&settings).unwrap();
        for exe in [dir.join("elsewhere/opendeck"), app.join("other")] {
            assert!(!rename(&dir, &exe).unwrap(), "{exe:?}");
            assert_eq!(fs::read(&settings).unwrap(), before);
        }
        let foreign =
            json!({"statusLine":{"type":"command","command":"printf 'changed'"}}).to_string();
        fs::write(&settings, &foreign).unwrap();
        let backup = fs::read(dir.join(".opendeck-statusline.json")).unwrap();
        assert!(!rename(&dir, &app.join("opendeck")).unwrap());
        assert_eq!(fs::read_to_string(&settings).unwrap(), foreign);
        assert_eq!(
            fs::read(dir.join(".opendeck-statusline.json")).unwrap(),
            backup
        );
    }

    #[test]
    fn a_rename_cut_short_after_the_backup_finishes_on_the_next_start() {
        let (_tmp, dir, app) = renamed_setup(None);
        let new = app.join("opendeck");
        let file = dir.join(".opendeck-statusline.json");
        let b: Backup = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        fs::write(
            &file,
            serde_json::to_vec(&Backup {
                original: b.original,
                executable: new.clone(),
            })
            .unwrap(),
        )
        .unwrap();
        assert!(rename(&dir, &new).unwrap());
        assert_eq!(
            update(&dir, &dir.join("cache"), &new, None).unwrap()["state"],
            "linked"
        );
    }
}
