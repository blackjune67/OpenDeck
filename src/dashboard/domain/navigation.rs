//! Whether every page of a folder can reach Up or Home. Also used by the device runtime
//! (`main.rs`) through the `dashboard` re-exports, so the signatures stay as they are.

use super::error::DomainError;
use super::{list, text};
use serde_json::Value;

// Only the bottom row and device inputs persist across layout pages.
// Follow page edges backwards from every exit to detect isolated cycles.
// An unassigned wide key (btn:13) counts as Up: holding it goes up on the deck
// (`App::press`), which is how a D200 without Up on screen leaves a folder.
pub fn shared_navigation(profile: &Value, extra: bool) -> Vec<&str> {
    let display = &profile["assignments"];
    let holds = &profile["long_press"];
    let mut shared = Vec::new();
    for (slot, default) in [
        ("btn:10", "page_prev"),
        ("btn:11", "home"),
        ("btn:12", "page_next"),
        ("btn:13", "up"),
    ] {
        // The default wide Up is itself a hold, so a custom hold replaces it.
        let default = if slot == "btn:13" && holds.get(slot).is_some() {
            ""
        } else {
            default
        };
        shared.push(display.get(slot).map(text).unwrap_or(default));
    }
    for slot in ["btn:10", "btn:11", "btn:12", "btn:13"] {
        if let Some(id) = holds[slot].as_str() {
            shared.push(id);
        }
    }
    if extra {
        for slot in [
            "phys:0",
            "phys:1",
            "knob:0:press",
            "knob:1:press",
            "knob:2:press",
        ] {
            shared.push(text(&profile["physical"][slot]));
        }
    }
    shared
}

pub fn reachable_exits(pages: &[Value], shared: &[&str]) -> Vec<bool> {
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
        let has = |id: &str| {
            shared.contains(&id)
                || list(page)
                    .iter()
                    .any(|k| super::press::tap(k) == id || k["long_press"] == id)
        };
        // `page:0` (go to page 0, the home) leaves the folder like Home does.
        if has("up") || has("home") || has("page:0") {
            safe[i] = true;
            pending.push(i);
        }
        // App::step_page stops at either end. A hold must not count as an
        // escape via a page edge that the deck cannot actually traverse.
        if i > 0 && has("page_prev") {
            incoming[i - 1].push(i);
        }
        if i + 1 < n && has("page_next") {
            incoming[i + 1].push(i);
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

pub fn validate_navigation(profile: &Value, extra: bool) -> Result<(), DomainError> {
    let shared = shared_navigation(profile, extra);
    fn visit(root: &Value, shared: &[&str]) -> Result<(), DomainError> {
        for folder in list(root)
            .iter()
            .flat_map(list)
            .filter(|key| key["pages"].is_array())
        {
            let pages = list(&folder["pages"]);
            let safe = reachable_exits(pages, shared);
            if let Some(i) = safe.iter().position(|ok| !ok) {
                return Err(DomainError::invalid(
                    "folder_no_exit",
                    format!(
                        "{} page {} cannot reach Up or Home. Assign an exit before saving.",
                        text(&folder["name"]),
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn holds_can_supply_or_replace_the_only_way_out() {
        let mut p = json!({
            "assignments":{"btn:11":"none"},
            "home_pages":[[{"name":"Dev","pages":[[""],[""]]}]]
        });
        assert!(validate_navigation(&p, false).is_ok());
        p["long_press"] = json!({"btn:13":"media_mute"});
        assert!(validate_navigation(&p, false).is_err());
        p["home_pages"][0][0]["pages"][1][0] =
            json!({"type":"press","tap":"summary","long_press":"up"});
        assert!(validate_navigation(&p, false).is_ok());
        p["assignments"]["btn:12"] = json!("none");
        assert!(validate_navigation(&p, false).is_err());
        p["long_press"]["btn:12"] = json!("page_next");
        assert!(validate_navigation(&p, false).is_ok());
        p["long_press"]["btn:12"] = json!("home");
        assert!(validate_navigation(&p, false).is_ok());
    }
}
