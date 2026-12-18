//! Settings and profile use cases. Each runs on a copy of the current config and returns the
//! new config only after it was saved, so a failure leaves the caller's config untouched.

use super::ports::{AppCatalog, ConfigBackup, ConfigStore, ProfileMedia};
use crate::dashboard::domain::error::DomainError;
use crate::dashboard::domain::migration;
use crate::dashboard::domain::profile::{execute, Command, Outcome};
use crate::dashboard::domain::{settings, Rules};
use serde_json::{Map, Value};

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The request breaks a rule; nothing was saved.
    Rule(DomainError),
    /// The rules passed but the store could not save; nothing changed.
    Store(String),
}

/// Apply a settings patch. Returns the saved config.
pub fn update_settings(
    schema: &Value,
    store: &mut impl ConfigStore,
    current: &Value,
    patch: &Map<String, Value>,
) -> Result<Value, Failure> {
    let errors = settings::validate_patch(schema, patch);
    if !errors.is_empty() {
        return Err(Failure::Rule(DomainError::Fields(errors)));
    }
    let mut cfg = current.clone();
    settings::apply(&mut cfg, patch);
    store.save(&cfg).map_err(Failure::Store)?;
    Ok(cfg)
}

#[derive(Debug)]
pub enum Done {
    /// A read; nothing changed.
    Read(Value),
    /// A command ran. `saved` is the new config when it changed and was saved, and `None`
    /// for a no-op (switching to the profile that is already active).
    State {
        saved: Option<Value>,
        created: Option<Value>,
    },
}

/// Run a profile command. A new profile gets its own media folder before the config is saved:
/// a copy of its source's, or an empty one (a folder left under a reused id is not its own).
/// Once a profile leaves both the list and the trash, its folder is removed after the save.
pub fn run_profile_command(
    store: &mut impl ConfigStore,
    media: &mut impl ProfileMedia,
    current: &Value,
    command: Command,
    extra: bool,
    rules: &Rules,
) -> Result<Done, Failure> {
    let source = match &command {
        Command::Create { source, .. } => Some(source.to_string()),
        _ => None,
    };
    let mut cfg = current.clone();
    match execute(&mut cfg, command, extra, rules).map_err(Failure::Rule)? {
        Outcome::Read(value) => Ok(Done::Read(value)),
        Outcome::State {
            save: false,
            created,
        } => Ok(Done::State {
            saved: None,
            created,
        }),
        Outcome::State {
            save: true,
            created,
        } => {
            let new_id = created.as_ref().and_then(|p| p["id"].as_str());
            if let (Some(source), Some(id)) = (&source, new_id) {
                let prepared = if source.is_empty() {
                    media.remove(id)
                } else {
                    media.copy(source, id)
                };
                prepared.map_err(|err| {
                    Failure::Store(format!(
                        "could not prepare the profile's media folder: {err}"
                    ))
                })?;
            }
            store.save(&cfg).map_err(Failure::Store)?;
            // Best effort: a folder left behind is cleared when its id is created again.
            let kept = profile_ids(&cfg);
            for id in profile_ids(current) {
                if !kept.contains(&id) {
                    let _ = media.remove(id);
                }
            }
            Ok(Done::State {
                saved: Some(cfg),
                created,
            })
        }
    }
}

/// Every profile id, listed or trashed.
fn profile_ids(cfg: &Value) -> Vec<&str> {
    ["items", "trash"]
        .into_iter()
        .flat_map(|bucket| cfg["profiles"][bucket].as_array().into_iter().flatten())
        .filter_map(|profile| profile["id"].as_str())
        .collect()
}

/// POST /api/deck/migration: build the migrated config on a copy and check it, back up the
/// file as it is, then write. A refused plan writes nothing and makes no backup; a failed
/// backup stops before the write; a failed write leaves the file and the caller unchanged.
/// Returns the saved config and where the backup was kept.
pub fn migrate(
    store: &mut (impl ConfigStore + ConfigBackup),
    current: &Value,
    body: &Value,
    extra: bool,
    rules: &Rules,
) -> Result<(Value, String), Failure> {
    let empty = Map::new();
    let resolutions = body["resolutions"].as_object().unwrap_or(&empty);
    let basis = body["basis"].as_str().unwrap_or_default();
    let next =
        migration::apply(current, basis, resolutions, extra, rules).map_err(Failure::Rule)?;
    let backup = store
        .backup()
        .map_err(|err| Failure::Store(format!("backup failed, nothing was changed: {err}")))?;
    store.save(&next).map_err(Failure::Store)?;
    Ok((next, backup))
}

/// The paths among `paths` whose app is not installed. Entries that are not text are skipped.
pub fn missing_apps<'a>(catalog: &impl AppCatalog, paths: &'a [Value]) -> Vec<&'a str> {
    paths
        .iter()
        .filter_map(Value::as_str)
        .filter(|path| !catalog.installed(path))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Records what it was asked to save; fails when told to.
    #[derive(Default)]
    struct Memory {
        saved: Vec<Value>,
        fail: bool,
    }

    impl ConfigStore for Memory {
        fn save(&mut self, cfg: &Value) -> Result<(), String> {
            if self.fail {
                return Err("disk full".into());
            }
            self.saved.push(cfg.clone());
            Ok(())
        }
    }

    // Backs up unless told to fail; records each backup.
    #[derive(Default)]
    struct Kept {
        store: Memory,
        backups: usize,
        fail_backup: bool,
    }

    impl ConfigStore for Kept {
        fn save(&mut self, cfg: &Value) -> Result<(), String> {
            self.store.save(cfg)
        }
    }

    impl ConfigBackup for Kept {
        fn backup(&mut self) -> Result<String, String> {
            if self.fail_backup {
                return Err("read-only folder".into());
            }
            self.backups += 1;
            Ok(format!("backup-{}", self.backups))
        }
    }

    #[test]
    fn migration_backs_up_before_writing_and_writes_nothing_when_refused_or_backup_fails() {
        static VOLUME: crate::dashboard::domain::ActionSpec =
            ("volume_up", "Volume up", true, false);
        let rules = Rules {
            action_spec: |a| (a == "volume_up").then_some(&VOLUME),
            ..RULES
        };
        let row = vec![json!(""); 10];
        let current = json!({"profiles":{"active":"A","items":[
            {"id":"A","name":"A","home_pages":[row],"assignments":{"btn:1":"volume_up","btn:10":"volume_up"}}
        ],"trash":[]}});
        let basis = migration::basis(&current, false);
        let body = json!({"basis": basis, "resolutions": {}});

        let mut store = Kept {
            fail_backup: true,
            ..Kept::default()
        };
        let err = migrate(&mut store, &current, &body, false, &rules).unwrap_err();
        assert!(matches!(err, Failure::Store(ref m) if m.contains("nothing was changed")));
        assert!(store.store.saved.is_empty(), "no write without a backup");

        let mut store = Kept::default();
        let stale = json!({"basis": "old", "resolutions": {}});
        assert!(migrate(&mut store, &current, &stale, false, &rules).is_err());
        assert_eq!(
            (store.backups, store.store.saved.len()),
            (0, 0),
            "a refused plan makes no backup"
        );

        let (cfg, backup) = migrate(&mut store, &current, &body, false, &rules).unwrap();
        assert_eq!(backup, "backup-1");
        assert_eq!(store.store.saved, vec![cfg.clone()]);
        assert_eq!(cfg["layout_format"], 2);
        assert_eq!(cfg["profiles"]["items"][0]["home_pages"][0][1], "volume_up");
        assert_eq!(
            cfg["profiles"]["items"][0]["assignments"],
            json!({"btn:10":"volume_up"})
        );

        // A failed write after the backup leaves the caller's config as it was.
        let mut store = Kept::default();
        store.store.fail = true;
        assert!(migrate(&mut store, &current, &body, false, &rules).is_err());
        assert!(current.get("layout_format").is_none());
    }

    /// Records what was asked of the media folders.
    #[derive(Default)]
    struct Folders {
        calls: Vec<String>,
        fail: bool,
    }

    impl ProfileMedia for Folders {
        fn copy(&mut self, from: &str, to: &str) -> Result<(), String> {
            self.calls.push(format!("copy {from} {to}"));
            if self.fail {
                return Err("read-only".into());
            }
            Ok(())
        }
        fn remove(&mut self, id: &str) -> Result<(), String> {
            self.calls.push(format!("remove {id}"));
            Ok(())
        }
    }

    // The profile commands used here consult none of the injected facts.
    fn active(cfg: &Value) -> &Value {
        cfg
    }

    const RULES: Rules = Rules {
        clock_styles: &["classic"],
        gif: None,
        actions: &[],
        action_spec: |_| None,
        is_media: |_| false,
        is_home_item: |_| false,
        home_default: [""; 10],
        valid_app: |_| false,
        valid_icon: |_| false,
        active_profile: active,
        profile_exists: |_, _| false,
        valid_page: |_| true,
    };

    fn profiles() -> Value {
        let mut cfg = json!({});
        crate::dashboard::domain::profile::normalize(&mut cfg, &RULES);
        cfg
    }

    #[test]
    fn settings_are_saved_only_when_valid_and_returned_only_when_saved() {
        let current = json!({"ui_lang": "en"});
        let mut store = Memory::default();
        let patch = json!({"ui_lang": "ko"});
        let cfg = update_settings(
            &settings::schema(),
            &mut store,
            &current,
            patch.as_object().unwrap(),
        )
        .unwrap();
        assert_eq!(cfg["ui_lang"], "ko");
        assert_eq!(store.saved, vec![cfg]);

        let bad = json!({"nope": 1});
        let err = update_settings(
            &settings::schema(),
            &mut store,
            &current,
            bad.as_object().unwrap(),
        )
        .unwrap_err();
        assert!(matches!(err, Failure::Rule(DomainError::Fields(_))));
        assert_eq!(store.saved.len(), 1, "an invalid patch is not saved");

        store.fail = true;
        let err = update_settings(
            &settings::schema(),
            &mut store,
            &current,
            patch.as_object().unwrap(),
        )
        .unwrap_err();
        assert_eq!(err, Failure::Store("disk full".into()));
        assert_eq!(current, json!({"ui_lang": "en"}));
    }

    #[test]
    fn profile_commands_save_changes_skip_no_ops_and_report_store_failures() {
        let current = profiles();
        let rules = &RULES;
        let mut store = Memory::default();
        let Done::State { saved, .. } = run_profile_command(
            &mut store,
            &mut Folders::default(),
            &current,
            Command::Switch("A"),
            false,
            rules,
        )
        .unwrap() else {
            panic!("switch is a state change");
        };
        assert_eq!(saved, None, "switching to the active profile saves nothing");
        assert!(store.saved.is_empty());

        let Done::State { saved, created } = run_profile_command(
            &mut store,
            &mut Folders::default(),
            &current,
            Command::Create {
                source: "",
                name: "",
            },
            false,
            rules,
        )
        .unwrap() else {
            panic!("create is a state change");
        };
        assert_eq!(created.unwrap()["id"], "B");
        assert_eq!(store.saved, vec![saved.unwrap()]);

        store.fail = true;
        let err = run_profile_command(
            &mut store,
            &mut Folders::default(),
            &current,
            Command::Rename {
                id: "A",
                name: "Work",
            },
            false,
            rules,
        )
        .unwrap_err();
        assert_eq!(err, Failure::Store("disk full".into()));
        assert_eq!(current, profiles(), "the caller's config is never changed");
    }

    #[test]
    fn media_folders_follow_new_copied_and_purged_profiles_but_not_the_trash() {
        let rules = &RULES;
        let mut store = Memory::default();
        let mut media = Folders::default();
        let mut run = |media: &mut Folders, cfg: &Value, command| {
            let Done::State { saved, .. } =
                run_profile_command(&mut store, media, cfg, command, false, rules).unwrap()
            else {
                panic!("a state change");
            };
            saved.unwrap()
        };
        let cfg = profiles();
        let create = Command::Create {
            source: "",
            name: "",
        };
        let cfg = run(&mut media, &cfg, create);
        assert_eq!(media.calls, ["remove B"], "a new profile starts empty");
        let copy = Command::Create {
            source: "A",
            name: "",
        };
        let cfg = run(&mut media, &cfg, copy);
        assert_eq!(media.calls[1..], ["copy A C"]);
        let delete = Command::Delete {
            id: "C",
            confirmed: false,
        };
        let cfg = run(&mut media, &cfg, delete);
        assert_eq!(media.calls.len(), 2, "a trashed profile keeps its files");
        let cfg = run(&mut media, &cfg, Command::Purge("C"));
        assert_eq!(media.calls[2..], ["remove C"]);

        // A copy that fails saves nothing.
        let mut failing = Folders {
            fail: true,
            ..Folders::default()
        };
        let mut store = Memory::default();
        let copy = Command::Create {
            source: "A",
            name: "",
        };
        let err =
            run_profile_command(&mut store, &mut failing, &cfg, copy, false, rules).unwrap_err();
        assert!(matches!(err, Failure::Store(ref m) if m.contains("media folder")));
        assert!(store.saved.is_empty());
    }

    struct Installed(&'static [&'static str]);

    impl AppCatalog for Installed {
        fn list(&self) -> std::collections::BTreeMap<String, &'static str> {
            self.0.iter().map(|p| (p.to_string(), "mine")).collect()
        }
        fn pick(&self, _: &str) -> Option<Value> {
            None
        }
        fn installed(&self, path: &str) -> bool {
            self.0.contains(&path)
        }
    }

    #[test]
    fn missing_apps_lists_text_paths_that_are_not_installed() {
        let paths = json!(["/A.app", 3, "/B.app", null]);
        let missing = missing_apps(&Installed(&["/A.app"]), paths.as_array().unwrap());
        assert_eq!(missing, vec!["/B.app"]);
    }
}
