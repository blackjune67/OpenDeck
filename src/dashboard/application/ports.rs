//! What the use cases need from the outside world.

use serde_json::Value;

/// Where a validated config is persisted. The runtime (`App`) stays the only owner of the
/// live config; a store keeps no second editable copy.
pub trait ConfigStore {
    /// Persist `cfg`. The error text is shown after "could not write config: ".
    fn save(&mut self, cfg: &Value) -> Result<(), String>;
}

/// A copy of the config file's bytes, as they are on disk, kept before a migration writes.
pub trait ConfigBackup {
    /// Keep a new backup; never overwrite an earlier one. Returns where it was kept.
    fn backup(&mut self) -> Result<String, String>;
}

/// The apps installed on this machine. Separate from the format check of an app key
/// (`Rules::valid_app`): an app that is not installed can still be a valid saved key.
pub trait AppCatalog {
    /// The installed apps the picker lists, by path, with their group ("mine" or
    /// "system"). Helpers and background apps are not listed but can still be picked
    /// and checked by path.
    fn list(&self) -> std::collections::BTreeMap<String, &'static str>;
    /// The key for an installed app (path, name, icon), or `None` if it is not installed.
    fn pick(&self, path: &str) -> Option<Value>;
    fn installed(&self, path: &str) -> bool;
}
