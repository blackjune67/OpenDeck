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
        if !cfg["profiles"].is_object() {
            cfg["profiles"] = json!({});
        }
        let id = next_id(cfg);
        cfg["profiles"]["active"] = json!(id);
        cfg["profiles"]["items"] = json!([
            {"id": id, "name": id, "assignments": display}
        ]);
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
    // Retain legacy display entries even when profiles already exist. Active
    // profiles resolve screen buttons exclusively from their own assignments.
    if !cfg["input_actions"].is_object() {
        cfg["input_actions"] = json!({});
    }
    cfg["input_actions"]
        .as_object_mut()
        .unwrap()
        .extend(globals.clone());

    migrate_layouts(cfg, &globals);
}

fn migrate_layouts(cfg: &mut Value, globals: &Map<String, Value>) {
    // Keep legacy config intact. Once assigned, the home follows its owner,
    // including through profile switches and profile trash/restore.
    let owner = list(&cfg["profiles"]["items"])
        .iter()
        .position(|p| p["id"] == cfg["profiles"]["active"]);
    let migrate = ["items", "trash"].iter().all(|bucket| {
        list(&cfg["profiles"][*bucket])
            .iter()
            .all(|p| p.get("home_pages").is_none())
    });
    let mut legacy = crate::HOME_DEFAULT.map(String::from);
    if let Some(slots) = cfg["home_layout"].as_array() {
        legacy = std::array::from_fn(|i| {
            slots
                .get(i)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        });
    }
    for bucket in ["items", "trash"] {
        let profiles = cfg["profiles"][bucket].as_array_mut().unwrap();
        for (index, profile) in profiles.iter_mut().enumerate() {
            if profile.get("home_pages").is_none() {
                profile["home_pages"] = if migrate && bucket == "items" && Some(index) == owner {
                    json!([legacy])
                } else {
                    empty_home()
                };
            }
            if profile.get("physical").is_none() {
                profile["physical"] = json!(globals);
            }
        }
    }
}

fn empty_home() -> Value {
    json!([vec![""; 10]])
}

// Folders own their pages inline. This makes cycles impossible and gives
// clones independent trees without references to another profile.
fn validate_pages(
    pages: &Value,
    depth: usize,
    names: &mut std::collections::HashSet<String>,
) -> Result<(), Reply> {
    if list(pages).is_empty() {
        return Err(error(422, "invalid_pages", "At least one page is required"));
    }
    for page in list(pages) {
        if list(page).len() != 10 {
            return Err(error(422, "invalid_page", "Expected ten shortcut slots"));
        }
        for key in list(page) {
            if let Some(id) = key.as_str() {
                if id.is_empty()
                    || matches!(id, "up" | "home" | "page_prev" | "page_next")
                    || matches!(
                        controls::action(id, false),
                        Some(controls::Action::System(controls::Job::Media(_)))
                    )
                    || crate::HOME_ITEMS.iter().any(|item| item.0 == id)
                {
                    continue;
                }
                return Err(error(422, "invalid_key", "Unknown shortcut"));
            }
            if key["type"] == "app" {
                if !crate::apps::valid(key) {
                    return Err(error(422, "invalid_app", "Invalid application shortcut"));
                }
                continue;
            }
            if depth >= 2 {
                return Err(error(
                    422,
                    "folder_depth",
                    "Only two folder levels are allowed",
                ));
            }
            let name = crate::util::text(&key["name"]).trim();
            if name.is_empty() || key["name"] != name {
                return Err(error(422, "folder_name", "Enter a trimmed folder name"));
            }
            if !names.insert(name.to_owned()) {
                return Err(error(
                    422,
                    "duplicate_folder",
                    "Folder name already exists in this profile",
                ));
            }
            if let Some(color) = key.get("color") {
                let hex = crate::util::text(color).strip_prefix('#').unwrap_or("");
                if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(error(
                        422,
                        "folder_color",
                        "Expected a #RRGGBB folder color",
                    ));
                }
            }
            if let Some(icon) = key.get("icon") {
                if icon.as_str().and_then(crate::apps::decode).is_none() {
                    return Err(error(
                        422,
                        "folder_icon",
                        "Expected a 196x196 PNG folder icon",
                    ));
                }
            }
            validate_pages(&key["pages"], depth + 1, names)?;
        }
    }
    Ok(())
}

pub fn describe(cfg: &Value, extra: bool) -> Value {
    let allowed = slots(extra);
    let globals: Map<_, _> = controls::profile(cfg)["physical"]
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

// Only the bottom row and device inputs persist across layout pages.
// Follow page edges backwards from every exit to detect isolated cycles.
pub(crate) fn shared_navigation(profile: &Value, extra: bool) -> Vec<&str> {
    let display = &profile["assignments"];
    let mut shared = Vec::new();
    for (slot, default) in [
        ("btn:10", "page_prev"),
        ("btn:11", "home"),
        ("btn:12", "page_next"),
        ("btn:13", ""),
    ] {
        shared.push(display.get(slot).map(crate::util::text).unwrap_or(default));
    }
    if extra {
        for slot in [
            "phys:0",
            "phys:1",
            "knob:0:press",
            "knob:1:press",
            "knob:2:press",
        ] {
            shared.push(crate::util::text(&profile["physical"][slot]));
        }
    }
    shared
}

pub(crate) fn reachable_exits(pages: &[Value], shared: &[&str]) -> Vec<bool> {
    if shared
        .iter()
        .any(|id| matches!(*id, "home" | "up" | "page:0"))
    {
        return vec![true; pages.len()];
    }
    let n = pages.len();
    let mut safe = vec![false; n];
    let mut pending = Vec::new();
    let mut incoming = vec![Vec::new(); n];
    for (i, page) in pages.iter().enumerate() {
        let has = |id: &str| shared.contains(&id) || list(page).iter().any(|k| k == id);
        if has("up") || has("home") {
            safe[i] = true;
            pending.push(i);
        }
        if has("page_prev") {
            incoming[(i + n - 1) % n].push(i);
        }
        if has("page_next") {
            incoming[(i + 1) % n].push(i);
        }
    }
    while let Some(i) = pending.pop() {
        for &from in &incoming[i] {
            if !safe[from] {
                safe[from] = true;
                pending.push(from);
            }
        }
    }
    safe
}

fn validate_navigation(profile: &Value, extra: bool) -> Result<(), Reply> {
    let shared = shared_navigation(profile, extra);
    fn visit(root: &Value, shared: &[&str]) -> Result<(), Reply> {
        for folder in list(root)
            .iter()
            .flat_map(list)
            .filter(|key| key["pages"].is_array())
        {
            let pages = list(&folder["pages"]);
            let safe = reachable_exits(pages, shared);
            if let Some(i) = safe.iter().position(|ok| !ok) {
                return Err(error(
                    422,
                    "folder_no_exit",
                    format!(
                        "{} page {} cannot reach Up or Home. Assign an exit before saving.",
                        crate::util::text(&folder["name"]),
                        i + 1
                    ),
                ));
            }
            visit(&folder["pages"], shared)?;
        }
        Ok(())
    }
    visit(&profile["home_pages"], &shared)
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
        } else if action["type"] == "app" && key != "btn:13" {
            (!crate::apps::valid(action)).then(|| "Invalid application shortcut".into())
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
            (&cfg["profiles"]["items"][index]["physical"][key] != action)
                .then(|| format!("slot not available on {model}"))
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
    let mut candidate = cfg["profiles"]["items"][index].clone();
    if let Some(pages) = body.get("home_pages") {
        validate_pages(pages, 0, &mut Default::default())?;
        candidate["home_pages"] = pages.clone();
    }
    // Commit the inline trees and their restore locations with the same draft.
    // Each deleted tree has its own namespace, independent of live folders.
    if let Some(trash) = body.get("folder_trash") {
        let invalid = || error(422, "invalid_trash", "Invalid folder trash");
        let mut ids = std::collections::HashSet::new();
        for entry in trash.as_array().ok_or_else(invalid)? {
            let id = entry["id"].as_str().ok_or_else(invalid)?;
            if id.is_empty()
                || !ids.insert(id)
                || !entry["page"].is_u64()
                || entry["slot"].as_u64().unwrap_or(10) >= 10
                || !(entry["parentId"].is_null() || entry["parentId"].is_string())
                || !entry["folder"]["pages"].is_array()
                || entry["folder"]["type"] == "app"
            {
                return Err(invalid());
            }
            let mut row = vec![json!(""); 10];
            row[0] = entry["folder"].clone();
            validate_pages(
                &json!([row]),
                usize::from(!entry["parentId"].is_null()),
                &mut Default::default(),
            )?;
        }
        candidate["folder_trash"] = trash.clone();
    }
    if body.get("assignments").is_some() {
        candidate["assignments"] = json!(display);
    }
    for (key, value) in globals.iter().filter(|(key, _)| allowed.contains(key)) {
        candidate["physical"][key] = value.clone();
    }
    validate_navigation(&candidate, extra)?;
    cfg["profiles"]["items"][index] = candidate;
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
    let mut assigned = Vec::new();
    for p in list(&cfg["profiles"]["items"]) {
        let prefix = if p["id"] == cfg["profiles"]["active"] {
            String::new()
        } else {
            format!("{}/", crate::util::text(&p["id"]))
        };
        assigned.extend(matching_slots(&p["physical"], &prefix));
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
        clear(&mut p["physical"]);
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
            let (default, assignments, home_pages, physical) = if source.is_empty() {
                (id.clone(), json!({}), empty_home(), json!({}))
            } else {
                let p = &cfg["profiles"]["items"][active_index(cfg, source)?];
                (
                    format!("{} copy", crate::util::text(&p["name"])),
                    p["assignments"].clone(),
                    p["home_pages"].clone(),
                    p["physical"].clone(),
                )
            };
            let requested = text("name");
            let label = name(if requested.is_empty() {
                &default
            } else {
                requested
            })?;
            let profile = json!({"id": id, "name": label, "assignments": assignments, "home_pages": home_pages, "physical": physical});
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

#[cfg(test)]
mod navigation_tests {
    use super::*;

    #[test]
    fn navigation_validates_combined_draft_and_all_nested_page_paths() {
        let blank = json!(vec![""; 10]);
        let mut pages = json!([blank]);
        pages[0][0] = json!({"name":"parent","pages":[blank]});
        let parent = &mut pages[0][0]["pages"][0];
        parent[9] = json!("up");
        parent[1] = json!({"name":"child","pages":[blank,blank,blank]});
        let child = &mut parent[1]["pages"];
        child[0][1] = json!("home");
        child[1][2] = json!("page_next");
        child[2][3] = json!("page_prev");
        let mut cfg = json!({});
        normalize(&mut cfg);
        let mut draft = json!({"home_pages":pages,"assignments":{
            "btn:10":"none","btn:11":"volume_up","btn:12":"none","btn:1":"home"
        }});
        let original = cfg.clone();
        let err = assignments(&mut cfg, &draft, false).unwrap_err();
        assert_eq!(err.status, 422);
        assert!(String::from_utf8(err.body)
            .unwrap()
            .contains("child page 2"));
        assert_eq!(cfg, original);
        draft["home_pages"][0][0]["pages"][0][1]["pages"][2][3] = json!("page_next");
        assert!(assignments(&mut cfg, &draft, false).is_ok());
        assert!(assignments(&mut cfg, &json!({"home_pages":pages}), false).is_err());
        for i in 10..14 {
            for id in ["home", "up"] {
                draft["home_pages"] = pages.clone();
                draft["assignments"][format!("btn:{i}")] = json!(id);
                assert!(assignments(&mut cfg, &draft, false).is_ok());
                draft["assignments"][format!("btn:{i}")] = json!("none");
            }
        }
        for slot in [
            "phys:0",
            "phys:1",
            "knob:0:press",
            "knob:1:press",
            "knob:2:press",
        ] {
            for id in ["home", "up"] {
                let mut cfg = original.clone();
                draft["global_assignments"] = json!({slot:id});
                assert!(assignments(&mut cfg, &draft, true).is_ok());
                let saved = cfg.clone();
                assert!(
                    assignments(&mut cfg, &json!({"global_assignments":{slot:"none"}}), true)
                        .is_err()
                );
                assert!(assignments(&mut cfg, &json!({"home_pages":pages}), false).is_err());
                assert_eq!(cfg, saved);
            }
        }
        assert!(assignments(
            &mut cfg,
            &json!({"global_assignments":{"knob:0:left":"home"}}),
            true
        )
        .is_err());
        assert!(assignments(&mut cfg, &json!({"assignments":{}}), false).is_ok());
    }
}
