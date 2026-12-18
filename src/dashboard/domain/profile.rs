//! Profiles: limits, names and ids, normalization of legacy configs, and the profile
//! commands (create, copy, switch, rename, delete, restore, purge).

use super::error::{DomainError, Kind};
use super::layout::{assignments, empty_home, global, slots};
use super::{list, text, Rules};
use serde_json::{json, Map, Value};

pub const MAX_ACTIVE: usize = 5;
pub const MAX_TRASH: usize = 5;

const STARTER_NAME: &str = "기본프로필";
const PREVIOUS_HOME: [&str; 10] = ["summary", "", "", "machines", "", "stocks", "", "", "", ""];

/// Bring a config to the current profile shape: at least one profile, a valid active id,
/// a trash list, and per-profile home pages and physical inputs migrated from legacy fields.
/// Unknown fields are kept.
pub fn normalize(cfg: &mut Value, rules: &Rules) {
    // A config with no profiles and no legacy layout fields starts in the current layout
    // format; any other config keeps its format until the user applies the migration.
    let fresh = ["profiles", "inputs", "input_actions", "home_layout"]
        .iter()
        .all(|key| cfg.get(*key).is_none());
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

    // A format-1 file can still overlay keys on its implicit home. Preserve
    // those positions until the user explicitly resolves the migration.
    let default_home = if fresh || super::format::is_current(cfg) {
        rules.home_default
    } else {
        PREVIOUS_HOME
    };
    migrate_layouts(cfg, &globals, default_home);
    // Fresh means nothing to move, checked on the result too: no profile holds keys 1–10.
    let covered = |p: &Value| {
        p["assignments"].as_object().is_some_and(|m| {
            m.keys().any(|k| {
                matches!(
                    k.strip_prefix("btn:").and_then(|n| n.parse::<u8>().ok()),
                    Some(0..=9)
                )
            })
        })
    };
    if fresh && !list(&cfg["profiles"]["items"]).iter().any(covered) {
        cfg["layout_format"] = json!(super::format::FORMAT);
    }
    update_starter(cfg, rules);
}

/// Keep the stable id used by knob shortcuts. Only adopt the new defaults once,
/// and never rearrange a saved custom layout or a legacy profile with overlays.
fn update_starter(cfg: &mut Value, rules: &Rules) {
    if super::format::format(cfg) != super::format::FORMAT
        || cfg["profiles"].get("starter_version").is_some()
    {
        return;
    }
    let profiles = &mut cfg["profiles"];
    if list(&profiles["items"]).len() != 1 || !list(&profiles["trash"]).is_empty() {
        return;
    }
    let first = &mut profiles["items"][0];
    if first["id"] != "A" || first["name"] != "A" {
        return;
    }
    first["name"] = json!(STARTER_NAME);
    if first["home_pages"] == json!([PREVIOUS_HOME])
        && first["assignments"]
            .as_object()
            .is_some_and(|keys| keys.is_empty())
    {
        first["home_pages"] = json!([rules.home_default]);
    }
    profiles["starter_version"] = json!(1);
}

fn migrate_layouts(cfg: &mut Value, globals: &Map<String, Value>, default_home: [&str; 10]) {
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
    let mut legacy = default_home.map(String::from);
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

pub fn describe(cfg: &Value, extra: bool, rules: &Rules) -> Value {
    let allowed = slots(extra);
    let globals: Map<_, _> = (rules.active_profile)(cfg)["physical"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| allowed.contains(key))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let p = &cfg["profiles"];
    let tokens: Map<_, _> = list(&p["items"])
        .iter()
        .map(|item| (text(&item["id"]).to_owned(), json!(base_token(item))))
        .collect();
    // Format 2: keys 1–10 an older OpenDeck wrote back are not part of any editor. Only
    // their count is told, for the move; the stored profile keeps them.
    let shown = |bucket: &str| -> Value {
        let mut ps = p[bucket].clone();
        if super::format::is_current(cfg) {
            for item in ps.as_array_mut().into_iter().flatten() {
                if let Some(m) = item["assignments"].as_object_mut() {
                    m.retain(|k, _| !super::format::is_top_key(k));
                }
            }
        }
        ps
    };
    json!({
        "slots": allowed,
        "clock_styles": rules.clock_styles,
        "actions": rules.actions.iter().map(|&(id, label, directional, prefix)| {
            json!({"id": id, "label": label, "directional": directional, "prefix": prefix})
        }).collect::<Vec<_>>(),
        "layout_format": super::format::format(cfg),
        "layout_leftovers": super::format::leftovers(cfg),
        "profiles": {"active": p["active"], "items": shown("items"), "trash": shown("trash"),
                     "max_active": MAX_ACTIVE, "max_trash": MAX_TRASH, "base_tokens": tokens},
        "global_assignments": globals,
    })
}

/// The save base of one profile: a digest of what a layout save can change in it. Only
/// answered with deck reads, never stored. It changes with any such edit of that profile,
/// from this dashboard, another window or the file, and not with the active profile,
/// brightness, other profiles or a rename (a layout save never writes the name). A restart
/// with an unchanged file keeps it, and so does a profile recreated with identical content:
/// neither can lose an edit.
pub fn base_token(profile: &Value) -> String {
    use std::hash::{Hash, Hasher};
    let mut content = profile.clone();
    if let Some(map) = content.as_object_mut() {
        map.remove("name");
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    content.to_string().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Refuse a save whose base no longer matches the stored profile: it was changed elsewhere,
/// moved to the trash, or deleted (and maybe recreated) since the editor read it.
fn check_base(cfg: &Value, id: &str, token: &str) -> Result<(), DomainError> {
    let find = |bucket: &str| {
        list(&cfg["profiles"][bucket])
            .iter()
            .find(|p| p["id"] == id)
            .cloned()
    };
    let (code, message) = match (find("items"), find("trash")) {
        (Some(p), _) if base_token(&p) == token => return Ok(()),
        (Some(_), _) => (
            "profile_changed",
            format!("profile {id} changed since it was read"),
        ),
        (None, Some(_)) => (
            "profile_trashed",
            format!("profile {id} was moved to the trash"),
        ),
        (None, None) => ("profile_deleted", format!("profile {id} was deleted")),
    };
    Err(DomainError::rule(Kind::Conflict, code, message))
}

fn active_index(cfg: &Value, id: &str) -> Result<usize, DomainError> {
    list(&cfg["profiles"]["items"])
        .iter()
        .position(|p| p["id"] == id)
        .ok_or_else(|| DomainError::rule(Kind::NotFound, "not_found", format!("no profile {id}")))
}

fn trash_index(cfg: &Value, id: &str) -> Result<usize, DomainError> {
    list(&cfg["profiles"]["trash"])
        .iter()
        .position(|p| p["id"] == id)
        .ok_or_else(|| {
            DomainError::rule(
                Kind::NotFound,
                "not_found",
                format!("no trashed profile {id}"),
            )
        })
}

fn name(value: &str) -> Result<&str, DomainError> {
    let value = value.trim();
    if value.is_empty() {
        return Err(DomainError::invalid("empty_name", "profile name is empty"));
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

/// Where a layout holds `target`, as "Folder 2·3" (page and key from 1; the home is "").
fn layout_refs(pages: &Value, target: &Value, folder: &str, out: &mut Vec<String>) {
    for (p, row) in list(pages).iter().enumerate() {
        for (i, key) in list(row).iter().enumerate() {
            if key == target {
                out.push(format!("{folder}{}·{}", p + 1, i + 1));
            } else if key["pages"].is_array() {
                layout_refs(
                    &key["pages"],
                    target,
                    &format!("{} ", text(&key["name"])),
                    out,
                );
            }
        }
    }
}

/// Empty every layout slot, folders included, whose action `drop` matches.
fn clear_layout(pages: &mut Value, drop: &dyn Fn(&str) -> bool) {
    for row in pages.as_array_mut().into_iter().flatten() {
        for key in row.as_array_mut().into_iter().flatten() {
            if key.as_str().is_some_and(drop) {
                *key = json!("");
            } else if key["pages"].is_array() {
                clear_layout(&mut key["pages"], drop);
            }
        }
    }
}

/// What deleting profile `id` affects. Physical button and knob slots are listed only when the
/// connected model has them (`extra`, the same test as the dashboard's `extra_inputs`): a D200
/// has no such controls, so naming them there would only confuse.
fn delete_plan(cfg: &Value, id: &str, extra: bool) -> Value {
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
    let mut in_layout = Vec::new();
    for p in list(&cfg["profiles"]["items"]) {
        let prefix = if p["id"] == cfg["profiles"]["active"] {
            String::new()
        } else {
            format!("{}/", text(&p["id"]))
        };
        if extra {
            assigned.extend(matching_slots(&p["physical"], &prefix));
        }
        assigned.extend(matching_slots(&p["assignments"], &prefix));
        let mut found = Vec::new();
        layout_refs(&p["home_pages"], &target, "", &mut found);
        for entry in list(&p["folder_trash"]) {
            let folder = format!("{}({}) ", text(&entry["folder"]["name"]), "trash");
            layout_refs(&entry["folder"]["pages"], &target, &folder, &mut found);
        }
        in_layout.extend(found.into_iter().map(|at| format!("{prefix}{at}")));
    }
    let trash = list(&cfg["profiles"]["trash"]);
    let full = trash.len() >= MAX_TRASH;
    json!({"assigned": assigned, "in_layout": in_layout, "trash_full": full, "oldest": full.then(|| &trash[0]["id"])})
}

fn delete(cfg: &mut Value, id: &str, confirmed: bool) -> Result<(), DomainError> {
    let index = active_index(cfg, id)?;
    if list(&cfg["profiles"]["items"]).len() <= 1 {
        return Err(DomainError::rule(
            Kind::Conflict,
            "last_profile",
            "the last remaining profile cannot be deleted",
        ));
    }
    let trash = cfg["profiles"]["trash"].as_array_mut().unwrap();
    if trash.len() >= MAX_TRASH {
        if !confirmed {
            return Err(DomainError::rule(
                Kind::Conflict,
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
    let gone = format!("profile:{id}");
    // Every profile, trashed ones included: a trashed profile restored later must not switch
    // to a new profile that reuses this id.
    let trashed = cfg["profiles"]["trash"].as_array_mut().unwrap();
    for p in trashed.iter_mut().filter(|p| p["id"] != id) {
        for map in ["assignments", "physical"] {
            if let Some(map) = p.get_mut(map) {
                clear(map);
            }
        }
        if let Some(pages) = p.get_mut("home_pages") {
            clear_layout(pages, &|action| action == gone);
        }
        for entry in p
            .get_mut("folder_trash")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            clear_layout(&mut entry["folder"]["pages"], &|action| action == gone);
        }
    }
    let items = cfg["profiles"]["items"].as_array_mut().unwrap();
    for p in items.iter_mut() {
        clear(&mut p["assignments"]);
        clear(&mut p["physical"]);
        // A layout slot that switched to the deleted profile becomes empty.
        clear_layout(&mut p["home_pages"], &|action| action == gone);
        for entry in p
            .get_mut("folder_trash")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            clear_layout(&mut entry["folder"]["pages"], &|action| action == gone);
        }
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

/// A profile command, already parsed from the request by the HTTP adapter.
pub enum Command<'a> {
    /// PUT /api/deck/assignments with the draft body.
    SaveAssignments(&'a Value),
    /// POST /api/profiles: a new profile, or a copy of `source` when it is not empty.
    Create {
        source: &'a str,
        name: &'a str,
    },
    Switch(&'a str),
    Rename {
        id: &'a str,
        name: &'a str,
    },
    DeletePlan(&'a str),
    Delete {
        id: &'a str,
        confirmed: bool,
    },
    Get(&'a str),
    Restore(&'a str),
    Purge(&'a str),
}

pub enum Outcome {
    /// Nothing changed; answer with this value.
    Read(Value),
    /// The config may have changed. `save` is false when the command was a no-op
    /// (switching to the profile that is already active).
    State { save: bool, created: Option<Value> },
}

/// Run a command against a candidate config. On error the config may be partly changed,
/// so callers run it on a copy and keep the copy only on success.
pub fn execute(
    cfg: &mut Value,
    command: Command,
    extra: bool,
    rules: &Rules,
) -> Result<Outcome, DomainError> {
    let mut created = None;
    let mut save = true;
    match command {
        Command::SaveAssignments(body) => {
            let pid = body["profile_id"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| text(&cfg["profiles"]["active"]));
            // Clients from before the token may omit it; they get no concurrent-edit protection.
            // In the new layout format a save must name its profile and base: a page loaded
            // before the migration would otherwise put keys 1–10 back or drop the new layout.
            let current = super::format::is_current(cfg);
            if current
                && (body["base_token"].as_str().is_none() || text(&body["profile_id"]).is_empty())
            {
                return Err(DomainError::rule(
                    Kind::Conflict,
                    "refresh_required",
                    "reload the dashboard before saving: the layout format changed",
                ));
            }
            if let Some(token) = body["base_token"].as_str() {
                check_base(cfg, pid, token)?;
            }
            let index = active_index(cfg, pid)?;
            assignments(cfg, index, body, extra, rules)?
        }
        Command::Create {
            source,
            name: requested,
        } => {
            if list(&cfg["profiles"]["items"]).len() >= MAX_ACTIVE {
                return Err(DomainError::rule(
                    Kind::Conflict,
                    "limit",
                    format!("at most {MAX_ACTIVE} active profiles"),
                ));
            }
            let id = next_id(cfg);
            let (default, assignments, home_pages, physical, clock) = if source.is_empty() {
                (id.clone(), json!({}), empty_home(), json!({}), [None, None])
            } else {
                let p = &cfg["profiles"]["items"][active_index(cfg, source)?];
                (
                    format!("{} copy", text(&p["name"])),
                    p["assignments"].clone(),
                    p["home_pages"].clone(),
                    p["physical"].clone(),
                    // The copy plays the same GIF: its file is copied with the profile.
                    [p.get("clock_style"), p.get("wide_gif")],
                )
            };
            let label = name(if requested.is_empty() {
                &default
            } else {
                requested
            })?;
            let mut profile = json!({"id": id, "name": label, "assignments": assignments, "home_pages": home_pages, "physical": physical});
            for (key, value) in ["clock_style", "wide_gif"].into_iter().zip(clock) {
                if let Some(value) = value {
                    profile[key] = value.clone();
                }
            }
            cfg["profiles"]["items"]
                .as_array_mut()
                .unwrap()
                .push(profile.clone());
            created = Some(profile);
        }
        Command::Switch(id) => {
            active_index(cfg, id)?;
            save = cfg["profiles"]["active"] != id;
            cfg["profiles"]["active"] = json!(id);
        }
        Command::Rename {
            id,
            name: requested,
        } => {
            let index = active_index(cfg, id)?;
            cfg["profiles"]["items"][index]["name"] = json!(name(requested)?);
        }
        Command::DeletePlan(id) => {
            active_index(cfg, id)?;
            return Ok(Outcome::Read(delete_plan(cfg, id, extra)));
        }
        Command::Delete { id, confirmed } => delete(cfg, id, confirmed)?,
        Command::Get(id) => {
            let index = active_index(cfg, id)?;
            return Ok(Outcome::Read(cfg["profiles"]["items"][index].clone()));
        }
        Command::Restore(id) => {
            let index = trash_index(cfg, id)?;
            if list(&cfg["profiles"]["items"]).len() >= MAX_ACTIVE {
                return Err(DomainError::rule(
                    Kind::Conflict,
                    "limit",
                    format!("at most {MAX_ACTIVE} active profiles; delete one first"),
                ));
            }
            let mut profile = cfg["profiles"]["trash"]
                .as_array_mut()
                .unwrap()
                .remove(index);
            // A profile it switched to may have been deleted while it was in the trash:
            // those keys turn off and those layout slots empty, as on a delete.
            let missing = |action: &str| {
                action
                    .strip_prefix("profile:")
                    .is_some_and(|other| other != id && !(rules.profile_exists)(cfg, other))
            };
            for map in ["assignments", "physical"] {
                for value in profile
                    .get_mut(map)
                    .and_then(Value::as_object_mut)
                    .into_iter()
                    .flatten()
                    .map(|(_, v)| v)
                {
                    if value.as_str().is_some_and(missing) {
                        *value = json!("none");
                    }
                }
            }
            clear_layout(&mut profile["home_pages"], &missing);
            for entry in profile
                .get_mut("folder_trash")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
            {
                clear_layout(&mut entry["folder"]["pages"], &missing);
            }
            cfg["profiles"]["items"]
                .as_array_mut()
                .unwrap()
                .push(profile);
        }
        Command::Purge(id) => {
            let index = trash_index(cfg, id)?;
            cfg["profiles"]["trash"]
                .as_array_mut()
                .unwrap()
                .remove(index);
        }
    }
    Ok(Outcome::State { save, created })
}
