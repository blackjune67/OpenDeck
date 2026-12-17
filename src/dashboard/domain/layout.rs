//! Home pages, folders, folder trash and input assignments: what a profile may hold.

use super::error::DomainError;
use super::navigation::validate_navigation;
use super::{list, text, Rules};
use serde_json::{json, Map, Value};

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

pub(super) fn global(key: &str) -> bool {
    key.starts_with("phys:") || key.starts_with("knob:")
}

pub(super) fn empty_home() -> Value {
    json!([vec![""; 10]])
}

// Folders own their pages inline. This makes cycles impossible and gives
// clones independent trees without references to another profile.
fn validate_pages(
    pages: &Value,
    depth: usize,
    names: &mut std::collections::HashSet<String>,
    rules: &Rules,
) -> Result<(), DomainError> {
    if list(pages).is_empty() {
        return Err(DomainError::invalid(
            "invalid_pages",
            "At least one page is required",
        ));
    }
    for page in list(pages) {
        if list(page).len() != 10 {
            return Err(DomainError::invalid(
                "invalid_page",
                "Expected ten shortcut slots",
            ));
        }
        for key in list(page) {
            if let Some(id) = key.as_str() {
                if id.is_empty()
                    || matches!(id, "up" | "home" | "page_prev" | "page_next")
                    || (rules.is_media)(id)
                    || (rules.is_home_item)(id)
                {
                    continue;
                }
                return Err(DomainError::invalid("invalid_key", "Unknown shortcut"));
            }
            if key["type"] == "app" {
                if !(rules.valid_app)(key) {
                    return Err(DomainError::invalid(
                        "invalid_app",
                        "Invalid application shortcut",
                    ));
                }
                continue;
            }
            if depth >= 2 {
                return Err(DomainError::invalid(
                    "folder_depth",
                    "Only two folder levels are allowed",
                ));
            }
            let name = text(&key["name"]).trim();
            if name.is_empty() || key["name"] != name {
                return Err(DomainError::invalid(
                    "folder_name",
                    "Enter a trimmed folder name",
                ));
            }
            if !names.insert(name.to_owned()) {
                return Err(DomainError::invalid(
                    "duplicate_folder",
                    "Folder name already exists in this profile",
                ));
            }
            if let Some(color) = key.get("color") {
                let hex = text(color).strip_prefix('#').unwrap_or("");
                if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(DomainError::invalid(
                        "folder_color",
                        "Expected a #RRGGBB folder color",
                    ));
                }
            }
            if let Some(icon) = key.get("icon") {
                if !icon.as_str().is_some_and(rules.valid_icon) {
                    return Err(DomainError::invalid(
                        "folder_icon",
                        "Expected a 196x196 PNG folder icon",
                    ));
                }
            }
            validate_pages(&key["pages"], depth + 1, names, rules)?;
        }
    }
    Ok(())
}

fn action_error(cfg: &Value, key: &str, value: &Value, rules: &Rules) -> Option<String> {
    let Some(action) = value.as_str().filter(|s| !s.is_empty()) else {
        return Some("action must be a non-empty string".into());
    };
    let Some(&(_, _, directional, _)) = (rules.action_spec)(action) else {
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
        .filter(|id| !(rules.profile_exists)(cfg, id))
    {
        return Some(format!("unknown profile: {id}"));
    }
    None
}

/// PUT /api/deck/assignments for the profile at `index`: validate the combined draft (keys,
/// physical inputs, home pages, folder trash) and commit it only if all of it is valid.
pub fn assignments(
    cfg: &mut Value,
    index: usize,
    body: &Value,
    extra: bool,
    rules: &Rules,
) -> Result<(), DomainError> {
    let empty = json!({});
    let display = body.get("assignments").unwrap_or(&empty).as_object();
    let globals = body.get("global_assignments").unwrap_or(&empty).as_object();
    let (Some(display), Some(globals)) = (display, globals) else {
        let mut errors = Map::new();
        errors.insert("_".into(), json!("assignments must be objects"));
        return Err(DomainError::Fields(errors));
    };
    let allowed = slots(extra);
    let mut errors = Map::new();
    for (key, action) in display {
        let message = if global(key) || !allowed.contains(key) {
            Some("not a display button slot".into())
        } else if action["type"] == "app" && key != "btn:13" {
            (!(rules.valid_app)(action)).then(|| "Invalid application shortcut".into())
        } else {
            action_error(cfg, key, action, rules)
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
            action_error(cfg, key, action, rules)
        };
        if let Some(message) = message {
            errors.insert(key.clone(), json!(message));
        }
    }
    if !errors.is_empty() {
        return Err(DomainError::Fields(errors));
    }
    let mut candidate = cfg["profiles"]["items"][index].clone();
    if let Some(style) = body.get("clock_style") {
        if !rules.clock_styles.contains(&text(style)) {
            return Err(DomainError::invalid(
                "invalid_clock_style",
                "Invalid clock style",
            ));
        }
        candidate["clock_style"] = style.clone();
    }
    if let Some(pages) = body.get("home_pages") {
        validate_pages(pages, 0, &mut Default::default(), rules)?;
        candidate["home_pages"] = pages.clone();
    }
    // Commit the inline trees and their restore locations with the same draft.
    // Each deleted tree has its own namespace, independent of live folders.
    if let Some(trash) = body.get("folder_trash") {
        let invalid = || DomainError::invalid("invalid_trash", "Invalid folder trash");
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
                rules,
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
