use super::{ApiRequest, Reply};
use crate::{controls, util::list};
use serde_json::{json, Map, Value};

const MAX_ACTIVE: usize = 5;
const MAX_TRASH: usize = 5;

pub fn slots(extra: bool) -> Vec<String> {
    let mut slots: Vec<_> = (0..14).map(|i| format!("btn:{i}")).collect();
    if extra {
        slots.extend((0..2).map(|i| format!("phys:{i}")));
        slots.extend((0..3).flat_map(|i| {
            ["left", "right", "press"].map(move |action| format!("knob:{i}:{action}"))
        }));
    }
    slots
}

fn global(key: &str) -> bool {
    key.starts_with("phys:") || key.starts_with("knob:")
}

pub fn normalize(cfg: &mut Value) {
    for bucket in ["items", "trash"] {
        if let Some(profiles) = cfg
            .get_mut("profiles")
            .and_then(|p| p.get_mut(bucket))
            .and_then(Value::as_array_mut)
        {
            profiles.retain(|p| p["id"].is_string());
        }
    }
    if list(&cfg["profiles"]["items"]).is_empty() {
        let display: Map<_, _> = slots(false)
            .into_iter()
            .filter_map(|key| cfg["inputs"].get(&key).cloned().map(|value| (key, value)))
            .chain(
                cfg["input_actions"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(key, _)| !global(key))
                    .map(|(key, value)| (key.clone(), value.clone())),
            )
            .collect();
        cfg["profiles"] = json!({"active": "A", "items": [
            {"id": "A", "name": "A", "assignments": display}
        ], "trash": []});
    }
    if !cfg["profiles"]["trash"].is_array() {
        cfg["profiles"]["trash"] = json!([]);
    }
    for bucket in ["items", "trash"] {
        for profile in cfg["profiles"][bucket].as_array_mut().unwrap() {
            if !profile["assignments"].is_object() {
                profile["assignments"] = json!({});
            }
            if !profile["name"].is_string() {
                profile["name"] = profile["id"].clone();
            }
        }
    }
    if !list(&cfg["profiles"]["items"])
        .iter()
        .any(|p| p["id"] == cfg["profiles"]["active"])
    {
        cfg["profiles"]["active"] = cfg["profiles"]["items"][0]["id"].clone();
    }
    let mut globals: Map<_, _> = ["inputs", "input_actions"]
        .into_iter()
        .flat_map(|section| cfg[section].as_object().into_iter().flatten())
        .filter(|(key, _)| global(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    for (i, id) in ["A", "B", "C"].into_iter().enumerate() {
        globals
            .entry(format!("knob:{i}:press"))
            .or_insert_with(|| json!(format!("profile:{id}")));
    }
    cfg["input_actions"] = json!(globals);
}

pub fn describe(cfg: &Value, extra: bool) -> Value {
    let allowed = slots(extra);
    let globals: Map<_, _> = cfg["input_actions"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| allowed.contains(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let p = &cfg["profiles"];
    json!({
        "slots": allowed,
        "actions": controls::ACTIONS.iter().map(|&(id, label, directional, prefix)| {
            json!({"id": id, "label": label, "directional": directional, "prefix": prefix})
        }).collect::<Vec<_>>(),
        "profiles": {"active": p["active"], "items": p["items"], "trash": p["trash"],
                     "max_active": MAX_ACTIVE, "max_trash": MAX_TRASH},
        "global_assignments": globals,
    })
}

fn error(status: u16, code: &str, message: impl Into<String>) -> Reply {
    Reply::json(status, json!({"error": code, "message": message.into()}))
}

fn active_index(cfg: &Value, id: &str) -> Result<usize, Reply> {
    list(&cfg["profiles"]["items"])
        .iter()
        .position(|p| p["id"] == id)
        .ok_or_else(|| error(404, "not_found", format!("no profile {id}")))
}

fn trash_index(cfg: &Value, id: &str) -> Result<usize, Reply> {
    list(&cfg["profiles"]["trash"])
        .iter()
        .position(|p| p["id"] == id)
        .ok_or_else(|| error(404, "not_found", format!("no trashed profile {id}")))
}

fn name(value: &str) -> Result<&str, Reply> {
    let value = value.trim();
    if value.is_empty() {
        return Err(error(422, "empty_name", "profile name is empty"));
    }
    Ok(value)
}

fn next_id(cfg: &Value) -> String {
    ('A'..='Z')
        .map(|c| c.to_string())
        .chain((1..).map(|i| format!("P{i}")))
        .find(|id| {
            !["items", "trash"]
                .into_iter()
                .flat_map(|key| list(&cfg["profiles"][key]))
                .any(|p| p["id"] == id.as_str())
        })
        .unwrap()
}

fn action_error(cfg: &Value, key: &str, value: &Value) -> Option<String> {
    let Some(action) = value.as_str().filter(|s| !s.is_empty()) else {
        return Some("action must be a non-empty string".into());
    };
    let Some(&(_, _, directional, _)) = controls::action_spec(action) else {
        return Some(format!("unknown action: {action}"));
    };
    if key.starts_with("knob:")
        && (key.ends_with(":left") || key.ends_with(":right"))
        && !directional
    {
        return Some(format!(
            "{action} is not a directional action (knob rotation accepts only directional actions)"
        ));
    }
    if let Some(id) = action
        .strip_prefix("profile:")
        .filter(|id| !controls::profile_exists(cfg, id))
    {
        return Some(format!("unknown profile: {id}"));
    }
    None
}

fn assignments(cfg: &mut Value, body: &Value, extra: bool) -> Result<(), Reply> {
    let pid = body["profile_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| crate::util::text(&cfg["profiles"]["active"]));
    let index = active_index(cfg, pid)?;
    let empty = json!({});
    let display = body.get("assignments").unwrap_or(&empty).as_object();
    let globals = body.get("global_assignments").unwrap_or(&empty).as_object();
    let (Some(display), Some(globals)) = (display, globals) else {
        return Err(Reply::json(
            422,
            json!({"error": "invalid", "errors": {"_": "assignments must be objects"}}),
        ));
    };
    let allowed = slots(extra);
    let mut errors = Map::new();
    for (key, action) in display {
        let message = if global(key) || !allowed.contains(key) {
            Some("not a display button slot".into())
        } else {
            action_error(cfg, key, action)
        };
        if let Some(message) = message {
            errors.insert(key.clone(), json!(message));
        }
    }
    for (key, action) in globals {
        let message = if !allowed.contains(key) {
            let model = if extra { "D200X" } else { "D200" };
            (&cfg["input_actions"][key] != action).then(|| format!("slot not available on {model}"))
        } else if !global(key) {
            Some("not a physical button / knob slot".into())
        } else {
            action_error(cfg, key, action)
        };
        if let Some(message) = message {
            errors.insert(key.clone(), json!(message));
        }
    }
    if !errors.is_empty() {
        return Err(Reply::json(
            422,
            json!({"error": "invalid", "errors": errors}),
        ));
    }
    if body.get("assignments").is_some() {
        cfg["profiles"]["items"][index]["assignments"] = json!(display);
    }
    for (key, value) in globals.iter().filter(|(key, _)| allowed.contains(key)) {
        cfg["input_actions"][key] = value.clone();
    }
    Ok(())
}

fn delete_plan(cfg: &Value, id: &str) -> Value {
    let target = json!(format!("profile:{id}"));
    let matching_slots = |map: &Value, prefix: &str| -> Vec<String> {
        map.as_object()
            .into_iter()
            .flatten()
            .filter(|(_, value)| **value == target)
            .map(|(key, _)| format!("{prefix}{key}"))
            .collect()
    };
    let mut assigned = matching_slots(&cfg["input_actions"], "");
    for p in list(&cfg["profiles"]["items"]) {
        let prefix = if p["id"] == cfg["profiles"]["active"] {
            String::new()
        } else {
            format!("{}/", crate::util::text(&p["id"]))
        };
        assigned.extend(matching_slots(&p["assignments"], &prefix));
    }
    let trash = list(&cfg["profiles"]["trash"]);
    let full = trash.len() >= MAX_TRASH;
    json!({"assigned": assigned, "trash_full": full, "oldest": full.then(|| &trash[0]["id"])})
}

fn delete(cfg: &mut Value, id: &str, confirmed: bool) -> Result<(), Reply> {
    let index = active_index(cfg, id)?;
    if list(&cfg["profiles"]["items"]).len() <= 1 {
        return Err(error(
            409,
            "last_profile",
            "the last remaining profile cannot be deleted",
        ));
    }
    let trash = cfg["profiles"]["trash"].as_array_mut().unwrap();
    if trash.len() >= MAX_TRASH {
        if !confirmed {
            return Err(error(
                409,
                "trash_full",
                format!("trash holds {MAX_TRASH}; confirm deleting the oldest"),
            ));
        }
        trash.drain(..=trash.len() - MAX_TRASH);
    }
    let target = json!(format!("profile:{id}"));
    let clear = |map: &mut Value| {
        if let Some(map) = map.as_object_mut() {
            for action in map.values_mut().filter(|v| **v == target) {
                *action = json!("none");
            }
        }
    };
    clear(&mut cfg["input_actions"]);
    let items = cfg["profiles"]["items"].as_array_mut().unwrap();
    for p in items.iter_mut() {
        clear(&mut p["assignments"]);
    }
    let removed = items.remove(index);
    if cfg["profiles"]["active"] == id {
        cfg["profiles"]["active"] = cfg["profiles"]["items"][0]["id"].clone();
    }
    cfg["profiles"]["trash"]
        .as_array_mut()
        .unwrap()
        .push(removed);
    Ok(())
}

pub enum Outcome {
    Read(Reply),
    State { save: bool, created: Option<Value> },
}

pub fn route(req: &ApiRequest, cfg: &mut Value, extra: bool) -> Result<Outcome, Reply> {
    use tiny_http::Method::*;
    let body = &req.body;
    let text = |key: &str| crate::util::text(&body[key]);
    let mut created = None;
    let mut save = true;
    let path: Vec<_> = req.path.split('/').collect();
    match (&req.method, path.as_slice()) {
        (Put, ["", "api", "deck", "assignments"]) => assignments(cfg, body, extra)?,
        (Post, ["", "api", "profiles"]) => {
            if list(&cfg["profiles"]["items"]).len() >= MAX_ACTIVE {
                return Err(error(
                    409,
                    "limit",
                    format!("at most {MAX_ACTIVE} active profiles"),
                ));
            }
            let id = next_id(cfg);
            let source = text("source");
            let (default, assignments) = if source.is_empty() {
                (id.clone(), json!({}))
            } else {
                let p = &cfg["profiles"]["items"][active_index(cfg, source)?];
                (
                    format!("{} copy", crate::util::text(&p["name"])),
                    p["assignments"].clone(),
                )
            };
            let requested = text("name");
            let label = name(if requested.is_empty() {
                &default
            } else {
                requested
            })?;
            let profile = json!({"id": id, "name": label, "assignments": assignments});
            cfg["profiles"]["items"]
                .as_array_mut()
                .unwrap()
                .push(profile.clone());
            created = Some(profile);
        }
        (Post, ["", "api", "profiles", "switch"]) => {
            let id = text("id");
            active_index(cfg, id)?;
            save = cfg["profiles"]["active"] != id;
            cfg["profiles"]["active"] = json!(id);
        }
        (Post, ["", "api", "profiles", id, "rename"]) if !id.is_empty() => {
            let index = active_index(cfg, id)?;
            cfg["profiles"]["items"][index]["name"] = json!(name(text("name"))?);
        }
        (Get, ["", "api", "profiles", id, "delete-plan"]) if !id.is_empty() => {
            active_index(cfg, id)?;
            return Ok(Outcome::Read(Reply::json(200, delete_plan(cfg, id))));
        }
        (Delete, ["", "api", "profiles", id]) if !id.is_empty() => {
            delete(cfg, id, req.confirm_trash_full)?;
        }
        (Get, ["", "api", "profiles", id]) if !id.is_empty() => {
            let index = active_index(cfg, id)
                .map_err(|_| Reply::json(404, json!({"error": "not_found"})))?;
            return Ok(Outcome::Read(Reply::json(
                200,
                cfg["profiles"]["items"][index].clone(),
            )));
        }
        (Post, ["", "api", "profiles", id, "restore"]) if !id.is_empty() => {
            let index = trash_index(cfg, id)?;
            if list(&cfg["profiles"]["items"]).len() >= MAX_ACTIVE {
                return Err(error(
                    409,
                    "limit",
                    format!("at most {MAX_ACTIVE} active profiles; delete one first"),
                ));
            }
            let profile = cfg["profiles"]["trash"]
                .as_array_mut()
                .unwrap()
                .remove(index);
            cfg["profiles"]["items"]
                .as_array_mut()
                .unwrap()
                .push(profile);
        }
        (Delete, ["", "api", "trash", id]) if !id.is_empty() => {
            let index = trash_index(cfg, id)?;
            cfg["profiles"]["trash"]
                .as_array_mut()
                .unwrap()
                .remove(index);
        }
        _ => return Err(Reply::not_found()),
    }
    Ok(Outcome::State { save, created })
}
