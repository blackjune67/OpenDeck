//! The config file: atomic replacement that keeps the file's permissions and trailing
//! newline, and change detection by modification time and size.

use crate::dashboard::application::ports::ConfigStore;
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
    pub fn write(&mut self, cfg: &Value) -> anyhow::Result<()> {
        use std::io::Write;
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
