//! Per-key hold actions. Layout keys carry their own hold through moves and copies.
//! Only string shortcuts need an envelope. App and folder objects retain their shape.
use super::{error::DomainError, text, Rules};
use serde_json::Value;

/// `page:N` must name a screen of the deck; other values pass.
pub fn valid_page_action(action: &str, rules: &Rules) -> bool {
    action
        .strip_prefix("page:")
        .is_none_or(|n| n.parse::<u8>().is_ok_and(rules.valid_page))
}

pub fn tap(key: &Value) -> &Value {
    if key["type"] == "press" {
        &key["tap"]
    } else {
        key
    }
}

fn invalid() -> DomainError {
    DomainError::invalid("invalid_long_press", "Invalid long press action")
}

fn validate_action(value: &Value, rules: &Rules) -> Result<(), DomainError> {
    let id = text(value);
    if id != "none"
        && valid_page_action(id, rules)
        && (rules.action_spec)(id).is_some_and(|spec| !spec.3 || id.starts_with("page:"))
    {
        return Ok(());
    }
    Err(invalid())
}

pub(super) fn validate_key<'a>(key: &'a Value, rules: &Rules) -> Result<&'a Value, DomainError> {
    if key["type"] == "press"
        && (!key["tap"].is_string()
            || key.get("long_press").is_none()
            || key.get("pages").is_some())
    {
        return Err(invalid());
    }
    if let Some(action) = key.get("long_press") {
        validate_action(action, rules)?;
    }
    Ok(tap(key))
}

/// Keys 11–14 are shared across the profile's home and folders. Layout keys
/// belong to a particular row, so they must never be saved here.
pub(super) fn apply(
    profile: &mut Value,
    changes: &Value,
    rules: &Rules,
) -> Result<(), DomainError> {
    let next = changes.as_object().ok_or_else(invalid)?;
    for (slot, value) in next {
        if !matches!(slot.as_str(), "btn:10" | "btn:11" | "btn:12" | "btn:13") {
            return Err(invalid());
        }
        validate_action(value, rules)?;
    }
    if next.is_empty() {
        if let Some(p) = profile.as_object_mut() {
            p.remove("long_press");
        }
    } else {
        profile["long_press"] = changes.clone();
    }
    Ok(())
}
