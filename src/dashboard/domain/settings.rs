//! Schema-driven settings: snapshot, validation and patching. The schema stays in
//! `dashboard/schema.json`.

use super::list;
use serde_json::{json, Map, Value};

pub fn schema() -> Value {
    serde_json::from_str(include_str!("../schema.json")).expect("valid dashboard settings schema")
}

pub fn snapshot(schema: &Value, cfg: &Value, revision: u64) -> Value {
    let values: Map<String, Value> = list(schema)
        .iter()
        .map(|spec| {
            let path = spec["path"].as_str().unwrap();
            let current = path.split('.').try_fold(cfg, |v, key| v.get(key));
            // Older configs used null for automatic model selection.
            let current = current.filter(|v| path != "device_model" || !v.is_null());
            (path.into(), current.unwrap_or(&spec["default"]).clone())
        })
        .collect();
    json!({"schema": schema, "revision": revision, "values": values})
}

pub fn validate_patch(schema: &Value, patch: &Map<String, Value>) -> Map<String, Value> {
    patch
        .iter()
        .filter_map(|(path, value)| {
            let error = list(schema)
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
        "enum" | "enum_int" => {
            let matches = if kind == "enum_int" {
                value
                    .as_f64()
                    .is_some_and(|v| options.iter().any(|o| o.as_f64() == Some(v)))
            } else {
                options.contains(value)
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
                format!("must be one of [{options}]")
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
        "string_list" if spec["group"] == "market" => {
            let Some(items) = value.as_array() else {
                return Some("must be a list of text".into());
            };
            if items.len() < spec["min"].as_u64().unwrap_or_default() as usize {
                return Some("select at least one item".into());
            }
            if items.len() > spec["max"].as_u64().unwrap() as usize {
                return Some("too many items".into());
            }
            let mut seen = std::collections::HashSet::new();
            for item in items {
                let Some(id) = item.as_str().filter(|s| !s.trim().is_empty()) else {
                    return Some("empty or invalid item".into());
                };
                if !seen.insert(id) {
                    return Some("duplicate item".into());
                }
                if spec["path"] == "market.portfolio"
                    && !(id.len() == 6 && id.bytes().all(|c| c.is_ascii_digit()))
                {
                    return Some("expected six digits".into());
                }
                if !options.is_empty() && !options.contains(item) {
                    return Some("unknown selection".into());
                }
            }
            None
        }
        "string_list" => valid(
            value
                .as_array()
                .is_some_and(|a| a.iter().all(Value::is_string)),
            "must be a list of text",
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
