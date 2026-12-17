//! Whether every page of a folder can reach Up or Home. Also used by the device runtime
//! (`main.rs`) through the `dashboard` re-exports, so the signatures stay as they are.

use super::error::DomainError;
use super::{list, text};
use serde_json::Value;

// Only the bottom row and device inputs persist across layout pages.
// Follow page edges backwards from every exit to detect isolated cycles.
// An unassigned wide key (btn:13) counts as Up: holding it goes up on the deck
// (`App::wide_hold_goes_up`), which is how a D200 without Up on screen leaves a folder.
pub fn shared_navigation(profile: &Value, extra: bool) -> Vec<&str> {
    let display = &profile["assignments"];
    let mut shared = Vec::new();
    for (slot, default) in [
        ("btn:10", "page_prev"),
        ("btn:11", "home"),
        ("btn:12", "page_next"),
        ("btn:13", "up"),
    ] {
        shared.push(display.get(slot).map(text).unwrap_or(default));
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
        let has = |id: &str| shared.contains(&id) || list(page).iter().any(|k| k == id);
        // `page:0` (go to page 0, the home) leaves the folder like Home does.
        if has("up") || has("home") || has("page:0") {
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
