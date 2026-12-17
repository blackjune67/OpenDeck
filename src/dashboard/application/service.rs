//! Settings and profile use cases. Each runs on a copy of the current config and returns the
//! new config only after it was saved, so a failure leaves the caller's config untouched.

use super::ports::{AppCatalog, ConfigStore};
use crate::dashboard::domain::error::DomainError;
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
    store: &mut impl ConfigStore,
    current: &Value,
    patch: &Map<String, Value>,
) -> Result<Value, Failure> {
    let errors = settings::validate_patch(patch);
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

/// Run a profile command.
pub fn run_profile_command(
    store: &mut impl ConfigStore,
    current: &Value,
    command: Command,
    extra: bool,
    rules: &Rules,
) -> Result<Done, Failure> {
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
            store.save(&cfg).map_err(Failure::Store)?;
            Ok(Done::State {
                saved: Some(cfg),
                created,
            })
        }
    }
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

    // The profile commands used here consult none of the injected facts.
    fn active(cfg: &Value) -> &Value {
        cfg
    }

    const RULES: Rules = Rules {
        clock_styles: &["classic"],
        actions: &[],
        action_spec: |_| None,
        is_media: |_| false,
        is_home_item: |_| false,
        home_default: [""; 10],
        valid_app: |_| false,
        valid_icon: |_| false,
        active_profile: active,
        profile_exists: |_, _| false,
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
        let cfg = update_settings(&mut store, &current, patch.as_object().unwrap()).unwrap();
        assert_eq!(cfg["ui_lang"], "ko");
        assert_eq!(store.saved, vec![cfg]);

        let bad = json!({"nope": 1});
        let err = update_settings(&mut store, &current, bad.as_object().unwrap()).unwrap_err();
        assert!(matches!(err, Failure::Rule(DomainError::Fields(_))));
        assert_eq!(store.saved.len(), 1, "an invalid patch is not saved");

        store.fail = true;
        let err = update_settings(&mut store, &current, patch.as_object().unwrap()).unwrap_err();
        assert_eq!(err, Failure::Store("disk full".into()));
        assert_eq!(current, json!({"ui_lang": "en"}));
    }

    #[test]
    fn profile_commands_save_changes_skip_no_ops_and_report_store_failures() {
        let current = profiles();
        let rules = &RULES;
        let mut store = Memory::default();
        let Done::State { saved, .. } =
            run_profile_command(&mut store, &current, Command::Switch("A"), false, rules).unwrap()
        else {
            panic!("switch is a state change");
        };
        assert_eq!(saved, None, "switching to the active profile saves nothing");
        assert!(store.saved.is_empty());

        let Done::State { saved, created } = run_profile_command(
            &mut store,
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
