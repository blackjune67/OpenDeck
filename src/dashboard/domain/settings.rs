//! Schema-driven settings: snapshot, validation and patching. The schema stays in
//! `dashboard/schema.json`.

use super::list;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

static SCHEMA: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../schema.json")).expect("valid dashboard settings schema")
});

pub fn snapshot(cfg: &Value, revision: u64) -> Value {
    let values: Map<String, Value> = list(&SCHEMA)
        .iter()
        .map(|spec| {
            let path = spec["path"].as_str().unwrap();
            let current = path.split('.').try_fold(cfg, |v, key| v.get(key));
            (path.into(), current.unwrap_or(&spec["default"]).clone())
        })
        .collect();
    json!({"schema": *SCHEMA, "revision": revision, "values": values})
}

pub fn validate_patch(patch: &Map<String, Value>) -> Map<String, Value> {
    patch
        .iter()
        .filter_map(|(path, value)| {
            let error = list(&SCHEMA)
                .iter()
                .find(|spec| spec["path"] == path.as_str())
                .map_or_else(
                    || Some("unknown setting".into()),
                    |spec| validate(spec, value),
                );
            error.map(|error| (path.clone(), json!(error)))
        })
        .collect()
}

fn validate(spec: &Value, value: &Value) -> Option<String> {
    let kind = spec["type"].as_str().unwrap();
    let options = list(&spec["options"]);
    let valid = |check: bool, error: &str| (!check).then(|| error.to_string());
    match kind {
        "bool" => valid(value.is_boolean(), "must be true or false"),
        "int" | "number" => {
            if kind == "int" && !value.is_i64() && !value.is_u64() {
                return Some("must be an integer".into());
            }
            let Some(number) = value.as_f64() else {
                return Some("must be a number".into());
            };
            if spec["min"].as_f64().is_some_and(|min| number < min) {
                return Some(format!("must be >= {}", spec["min"]));
            }
            if spec["max"].as_f64().is_some_and(|max| number > max) {
                return Some(format!("must be <= {}", spec["max"]));
            }
            None
        }
        "string" => valid(value.is_string(), "must be text"),
        "nullable_string" => valid(
            value.is_null() || value.is_string(),
            "must be text or empty",
        ),
        "enum" | "enum_int" | "enum_null" => {
            let matches = if kind == "enum_int" {
                value
                    .as_f64()
                    .is_some_and(|v| options.iter().any(|o| o.as_f64() == Some(v)))
            } else {
                options.contains(value) || (kind == "enum_null" && value.is_null())
            };
            (!matches).then(|| {
                let options = options
                    .iter()
                    .map(|option| match option.as_str() {
                        Some(s) => format!("'{s}'"),
                        None => option.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let choices = if kind == "enum_null" {
                    "empty or one of"
                } else {
                    "one of"
                };
                format!("must be {choices} [{options}]")
            })
        }
        "slot_list" => valid(
            value.as_array().is_some_and(|a| {
                a.len() <= 10
                    && a.iter().all(|v| {
                        v.as_str()
                            .is_some_and(|s| s.is_empty() || options.iter().any(|o| o == s))
                    })
            }),
            "must be at most 10 slots, each empty or a known shortcut",
        ),
        "string_list" => valid(
            value
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_string)),
            "must be a list of text",
        ),
        "host_list" => valid(
            value
                .as_array()
                .is_some_and(|a| a.iter().all(|v| v.is_string() || v.is_null())),
            "must be a list of ssh targets (null = this Mac)",
        ),
        "object_list" => {
            let Some(rows) = value.as_array() else {
                return Some("must be a list".into());
            };
            for (i, row) in rows.iter().enumerate() {
                if !row.is_object() {
                    return Some(format!("item {} must be an object", i + 1));
                }
                for field in list(&spec["fields"]) {
                    let name = field["path"].as_str().unwrap();
                    let error = match row.get(name) {
                        Some(v) => validate(field, v),
                        None => valid(field["type"] != "string", "required"),
                    };
                    if let Some(error) = error {
                        return Some(format!("item {} {name}: {error}", i + 1));
                    }
                }
            }
            None
        }
        _ => unreachable!("unknown settings type {kind}"),
    }
}

pub fn apply(cfg: &mut Value, patch: &Map<String, Value>) {
    for (path, value) in patch {
        let mut target = &mut *cfg;
        for part in path.split('.') {
            if !target.is_object() {
                *target = json!({});
            }
            target = &mut target[part];
        }
        *target = value.clone();
    }
}
