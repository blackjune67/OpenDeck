//! The config file: atomic replacement that keeps the file's permissions and trailing
//! newline, change detection by modification time and size, and backups before a migration.

use crate::dashboard::application::ports::{ConfigBackup, ConfigStore};
use crate::dashboard::domain::migration;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub struct ConfigFile {
    path: PathBuf,
    signature: Option<(SystemTime, u64)>,
}

impl ConfigFile {
    pub fn new(path: PathBuf) -> Self {
        let mut file = Self {
            path,
            signature: None,
        };
        file.signature = file.read_signature();
        file
    }

    fn read_signature(&self) -> Option<(SystemTime, u64)> {
        let stat = fs::metadata(&self.path).ok()?;
        Some((stat.modified().ok()?, stat.len()))
    }

    /// The file's contents if it changed since the last load or save. The new signature is
    /// recorded first, so a file that does not parse is not read again until it changes.
    pub fn changed(&mut self) -> Option<anyhow::Result<Value>> {
        let signature = self.read_signature();
        if signature.is_none() || signature == self.signature {
            return None;
        }
        self.signature = signature;
        Some(crate::config::load_config(&self.path))
    }

    /// Replace the file with `cfg`. On failure the file and the recorded signature are unchanged.
    /// A config in a layout format newer than this build knows is never written.
    pub fn write(&mut self, cfg: &Value) -> anyhow::Result<()> {
        use std::io::Write;
        if migration::format(cfg) > migration::FORMAT {
            anyhow::bail!(
                "layout format {} is newer than this OpenDeck supports ({})",
                migration::format(cfg),
                migration::FORMAT
            );
        }
        let parent = self.path.parent().filter(|p| !p.as_os_str().is_empty());
        let mut tmp = tempfile::NamedTempFile::new_in(parent.unwrap_or(Path::new(".")))?;
        if let Ok(stat) = fs::metadata(&self.path) {
            tmp.as_file().set_permissions(stat.permissions())?;
        }
        serde_json::to_writer_pretty(&mut tmp, cfg)?;
        tmp.write_all(b"\n")?;
        tmp.persist(&self.path)?;
        self.signature = self.read_signature();
        Ok(())
    }
}

impl ConfigFile {
    /// Where backups of this file go: `<file>.backups/` next to it, readable by the owner only.
    pub fn backup_dir(&self) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".backups");
        self.path.with_file_name(name)
    }

    /// Copy the file's bytes as they are on disk to a new file in [`Self::backup_dir`]. The
    /// name is unique and the file is created new, so an earlier backup is never replaced.
    pub fn backup(&self) -> anyhow::Result<PathBuf> {
        use std::io::Write;
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
        let bytes = fs::read(&self.path)?;
        let dir = self.backup_dir();
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        let stem = self.path.file_stem().unwrap_or_default().to_string_lossy();
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S%.f");
        let path = dir.join(format!(
            "{stem}-before-layout-format-{}-{stamp}.json",
            migration::FORMAT
        ));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        Ok(path)
    }
}

impl ConfigBackup for ConfigFile {
    fn backup(&mut self) -> Result<String, String> {
        ConfigFile::backup(self)
            .map(|path| path.display().to_string())
            .map_err(|err| err.to_string())
    }
}

impl ConfigStore for ConfigFile {
    fn save(&mut self, cfg: &Value) -> Result<(), String> {
        self.write(cfg).map_err(|err| err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn backups_keep_the_bytes_privately_never_overwrite_and_newer_formats_are_not_written() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deck.json");
        let raw = "{ \"ui_lang\" :\"ko\" }  ";
        fs::write(&path, raw).unwrap();
        let mut file = ConfigFile::new(path.clone());
        let first = file.backup().unwrap();
        let second = file.backup().unwrap();
        assert_ne!(first, second, "a second backup does not replace the first");
        assert_eq!(
            first.parent().unwrap(),
            dir.path().join("deck.json.backups")
        );
        for backup in [&first, &second] {
            assert_eq!(
                fs::read_to_string(backup).unwrap(),
                raw,
                "the bytes as on disk"
            );
            assert_eq!(
                fs::metadata(backup).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let mode = fs::metadata(first.parent().unwrap())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);

        // A backup that cannot be made fails; nothing else is touched.
        let other = dir.path().join("other.json");
        fs::write(&other, raw).unwrap();
        fs::write(dir.path().join("other.json.backups"), "not a folder").unwrap();
        assert!(ConfigFile::new(other.clone()).backup().is_err());
        assert_eq!(fs::read_to_string(&other).unwrap(), raw);

        let err = file.write(&json!({"layout_format": 3})).unwrap_err();
        assert!(err.to_string().contains("newer"));
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
        file.write(&json!({"layout_format": 2})).unwrap();
    }

    #[test]
    fn reports_outside_edits_once_and_not_its_own_writes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "{}").unwrap();
        let mut file = ConfigFile::new(path.clone());
        assert!(file.changed().is_none(), "unchanged since it was opened");

        // Each write changes the size, so the check does not depend on timestamp precision.
        fs::write(&path, r#"{"a": 1}"#).unwrap();
        assert_eq!(file.changed().unwrap().unwrap()["a"], 1);
        assert!(file.changed().is_none(), "an edit is reported once");

        file.write(&json!({"b": 22})).unwrap();
        assert!(
            file.changed().is_none(),
            "its own save is not an outside edit"
        );
        assert!(fs::read_to_string(&path).unwrap().ends_with("}\n"));

        fs::write(&path, "{ broken").unwrap();
        assert!(file.changed().unwrap().is_err());
        assert!(
            file.changed().is_none(),
            "a broken file is not read again until it changes"
        );
    }
}
