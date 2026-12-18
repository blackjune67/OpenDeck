//! The one-time move of keys 1–10 into the layout (layout format 2).
//!
//! Format 1 keeps two places for keys 1–10 of the first home page: the layout slot and a
//! profile key `assignments["btn:i"]` that covers it on the device. Format 2 keeps only the
//! layout, which then also holds actions (`volume_up`, `page:3`, `profile:B`). Nothing here
//! writes: [`plan`] describes the move, [`apply`] builds the migrated config on a copy and
//! [`verify`] checks every value landed where the plan said, once.

use super::error::{DomainError, Kind};
use super::{list, text, Rules};
use serde_json::{json, Map, Value};

pub use super::format::{format, is_current, FORMAT};

/// What happens to one covered slot.
#[derive(Debug, Clone, PartialEq)]
pub enum Case {
    /// An action or app over an empty slot: it moves into the slot.
    Move,
    /// The same value on both sides: kept once.
    Same,
    /// `none` over an empty slot: the slot stays empty.
    NoneOverEmpty,
    /// `none` over something: show it again, or keep the slot empty and put it elsewhere.
    NoneOverItem,
    /// Two different values: one keeps the slot, the other needs an empty slot elsewhere.
    Both,
    /// A value that cannot be moved as it is. The user fixes it first; nothing is applied.
    Hold(&'static str),
    /// A value that cannot be moved as it is, where the user has no way to fix it first: in a
    /// trashed profile (no edits without a restore), or a key an older OpenDeck wrote back
    /// into a format-2 config (hidden from every editor, unused by the deck). The move
    /// removes it, shown in the preview; the slot keeps what it holds and the backup keeps
    /// the value.
    Drop(&'static str),
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub bucket: &'static str,
    pub profile: String,
    pub slot: usize,
    pub assigned: Value,
    pub item: Value,
    pub case: Case,
}

impl Entry {
    /// The key a resolution is sent under.
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.bucket, self.profile, self.slot)
    }

    fn needs_choice(&self) -> bool {
        matches!(self.case, Case::NoneOverItem | Case::Both)
    }
}

fn empty(v: &Value) -> bool {
    v.is_null() || v == ""
}

fn hold_reason(cfg: &Value, value: &Value, rules: &Rules) -> Option<&'static str> {
    if value["type"] == "app" {
        return (!(rules.valid_app)(value)).then_some("invalid_app");
    }
    let Some(action) = value.as_str().filter(|s| !s.is_empty()) else {
        return Some("unknown_value");
    };
    if (rules.action_spec)(action).is_none() {
        return Some("unknown_action");
    }
    if let Some(id) = action.strip_prefix("profile:") {
        if !(rules.profile_exists)(cfg, id) {
            return Some("missing_profile");
        }
    }
    if !super::layout::valid_page_action(action, rules) {
        return Some("invalid_page");
    }
    None
}

/// Every covered slot of every profile, active and trashed, in profile then slot order. In
/// format 2 these are only keys an older OpenDeck wrote back (see [`super::format::leftovers`]).
pub fn entries(cfg: &Value, rules: &Rules) -> Vec<Entry> {
    if format(cfg) > FORMAT {
        return Vec::new();
    }
    let mut out = Vec::new();
    for bucket in ["items", "trash"] {
        for p in list(&cfg["profiles"][bucket]) {
            for slot in 0..10 {
                let Some(assigned) = p["assignments"].get(format!("btn:{slot}")) else {
                    continue;
                };
                let item = p["home_pages"][0][slot].clone();
                let case = if let Some(reason) = (assigned != "none")
                    .then(|| hold_reason(cfg, assigned, rules))
                    .flatten()
                {
                    if bucket == "trash" || is_current(cfg) {
                        Case::Drop(reason)
                    } else {
                        Case::Hold(reason)
                    }
                } else if assigned == "none" {
                    if empty(&item) {
                        Case::NoneOverEmpty
                    } else {
                        Case::NoneOverItem
                    }
                } else if empty(&item) {
                    Case::Move
                } else if *assigned == item {
                    Case::Same
                } else {
                    Case::Both
                };
                out.push(Entry {
                    bucket,
                    profile: text(&p["id"]).to_owned(),
                    slot,
                    assigned: assigned.clone(),
                    item,
                    case,
                });
            }
        }
    }
    out
}

/// A digest of the whole config and the model: an apply is refused unless the config is
/// still the one the plan was made from.
pub fn basis(cfg: &Value, extra: bool) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    cfg.to_string().hash(&mut hasher);
    extra.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// Empty slots of a profile's home pages that a moved value may take: not a slot that has
/// its own covered value on the first page.
fn free_slots(p: &Value) -> Vec<(usize, usize)> {
    let covered = |page: usize, slot: usize| {
        page == 0 && p["assignments"].get(format!("btn:{slot}")).is_some()
    };
    list(&p["home_pages"])
        .iter()
        .enumerate()
        .flat_map(|(page, row)| {
            list(row)
                .iter()
                .enumerate()
                .filter(move |(slot, v)| empty(v) && !covered(page, *slot))
                .map(move |(slot, _)| (page, slot))
        })
        .collect()
}

fn case_name(case: &Case) -> &'static str {
    match case {
        Case::Move => "move",
        Case::Same => "same",
        Case::NoneOverEmpty => "none",
        Case::NoneOverItem => "none_over",
        Case::Both => "both",
        Case::Hold(_) => "hold",
        Case::Drop(_) => "drop",
    }
}

/// GET /api/deck/migration: the format, the basis to send back, and each covered slot with
/// the empty slots its profile offers for a value that must move.
pub fn plan(cfg: &Value, extra: bool, rules: &Rules) -> Value {
    let entries = entries(cfg, rules);
    let profile = |e: &Entry| {
        list(&cfg["profiles"][e.bucket])
            .iter()
            .find(|p| p["id"] == e.profile.as_str())
            .cloned()
            .unwrap_or_default()
    };
    json!({
        "format": format(cfg),
        "target": FORMAT,
        "basis": basis(cfg, extra),
        "entries": entries.iter().map(|e| {
            let p = profile(e);
            let mut entry = json!({
                "key": e.key(), "bucket": e.bucket, "profile": e.profile, "name": p["name"],
                "slot": e.slot, "case": case_name(&e.case), "assigned": e.assigned, "item": e.item,
            });
            if let Case::Hold(reason) | Case::Drop(reason) = e.case {
                entry["reason"] = json!(reason);
            }
            if e.needs_choice() {
                entry["free"] = json!(free_slots(&p).iter().map(|(page, slot)| json!({"page": page, "slot": slot})).collect::<Vec<_>>());
                entry["pages"] = json!(list(&p["home_pages"]).len());
            }
            entry
        }).collect::<Vec<_>>(),
    })
}

/// What the user chose for one slot that needs a choice.
#[derive(Debug, Clone, PartialEq)]
enum Choice {
    /// `none` over something: drop the `none`, the slot shows its item again.
    Show,
    /// Keep the slot's item; the other value goes to `to`.
    KeepItem(usize, usize),
    /// The profile key's value takes the slot; the item goes to `to` (for `none`: the slot
    /// stays empty and the item is kept at `to`).
    KeepAssigned(usize, usize),
}

fn invalid(code: &'static str, message: impl Into<String>) -> DomainError {
    DomainError::invalid(code, message)
}

fn choice(entry: &Entry, value: Option<&Value>) -> Result<Choice, DomainError> {
    let key = entry.key();
    let Some(value) = value else {
        return Err(invalid(
            "migration_unresolved",
            format!("choose what happens to {key}"),
        ));
    };
    let to = || -> Result<(usize, usize), DomainError> {
        let page = value["to"]["page"].as_u64();
        let slot = value["to"]["slot"].as_u64().filter(|s| *s < 10);
        match (page, slot) {
            (Some(p), Some(s)) => Ok((p as usize, s as usize)),
            _ => Err(invalid(
                "migration_destination",
                format!("{key}: choose an empty slot"),
            )),
        }
    };
    match (&entry.case, text(&value["keep"])) {
        (Case::NoneOverItem, "show") => Ok(Choice::Show),
        (Case::NoneOverItem, "assigned") | (Case::Both, "assigned") => {
            let (p, s) = to()?;
            Ok(Choice::KeepAssigned(p, s))
        }
        (Case::Both, "item") => {
            let (p, s) = to()?;
            Ok(Choice::KeepItem(p, s))
        }
        _ => Err(invalid(
            "migration_unresolved",
            format!("{key}: unknown choice"),
        )),
    }
}

/// Put `value` into an empty slot of the root home pages. `page == pages.len()` adds a page,
/// but only when the user confirmed a new page.
fn place(
    pages: &mut Vec<Value>,
    (page, slot): (usize, usize),
    value: Value,
    new_page: bool,
    key: &str,
) -> Result<(), DomainError> {
    if page == pages.len() && new_page {
        pages.push(json!(vec![""; 10]));
    }
    let Some(target) = pages.get_mut(page).and_then(|row| row.get_mut(slot)) else {
        return Err(invalid(
            "migration_destination",
            format!("{key}: page {} does not exist", page + 1),
        ));
    };
    if !empty(target) {
        return Err(invalid(
            "migration_destination",
            format!("{key}: page {} key {} is not empty", page + 1, slot + 1),
        ));
    }
    *target = value;
    Ok(())
}

/// The migrated config, built on a copy. Refused when the config is already migrated, when
/// it is no longer the one the plan was made from, when a slot holds a value that cannot
/// move, or when a choice is missing or points at a slot that is not empty.
pub fn apply(
    cfg: &Value,
    sent_basis: &str,
    resolutions: &Map<String, Value>,
    extra: bool,
    rules: &Rules,
) -> Result<Value, DomainError> {
    if format(cfg) > FORMAT {
        return Err(DomainError::rule(
            Kind::Conflict,
            "format_newer",
            "this config comes from a newer OpenDeck; it is read only here",
        ));
    }
    if is_current(cfg) && super::format::leftovers(cfg) == 0 {
        return Err(DomainError::rule(
            Kind::Conflict,
            "already_migrated",
            "this config already uses the new layout format",
        ));
    }
    if sent_basis != basis(cfg, extra) {
        return Err(DomainError::rule(
            Kind::Conflict,
            "migration_changed",
            "the config changed since the preview; review it again",
        ));
    }
    let plan = entries(cfg, rules);
    if let Some(e) = plan.iter().find(|e| matches!(e.case, Case::Hold(_))) {
        return Err(invalid(
            "migration_blocked",
            format!("{}: fix this key before moving", e.key()),
        ));
    }
    let mut next = cfg.clone();
    // Choices first, on the copy: later destinations see earlier ones as taken.
    for e in &plan {
        let Some(profile) = next["profiles"][e.bucket]
            .as_array_mut()
            .and_then(|ps| ps.iter_mut().find(|p| p["id"] == e.profile.as_str()))
        else {
            return Err(invalid(
                "migration_changed",
                format!("{}: profile not found", e.key()),
            ));
        };
        let covered = |(page, slot): (usize, usize)| {
            page == 0
                && plan
                    .iter()
                    .any(|o| o.bucket == e.bucket && o.profile == e.profile && o.slot == slot)
        };
        let new_page = resolutions
            .get(&e.key())
            .is_some_and(|r| r["new_page"] == true);
        let Some(pages) = profile["home_pages"].as_array_mut() else {
            return Err(invalid(
                "invalid_pages",
                format!("{}: no home pages", e.key()),
            ));
        };
        if pages.first().and_then(|row| row.get(e.slot)).is_none() {
            return Err(invalid(
                "invalid_pages",
                format!("{}: the first home page is not ten keys", e.key()),
            ));
        }
        match e.case {
            Case::Move => pages[0][e.slot] = e.assigned.clone(),
            Case::Same | Case::NoneOverEmpty | Case::Drop(_) => {}
            Case::NoneOverItem | Case::Both => match choice(e, resolutions.get(&e.key()))? {
                Choice::KeepItem(p, s) | Choice::KeepAssigned(p, s) if covered((p, s)) => {
                    return Err(invalid(
                        "migration_destination",
                        format!("{}: key {} has its own key to move", e.key(), s + 1),
                    ));
                }
                Choice::Show => {}
                Choice::KeepItem(p, s) => {
                    place(pages, (p, s), e.assigned.clone(), new_page, &e.key())?
                }
                Choice::KeepAssigned(p, s) => {
                    let moved = std::mem::replace(
                        &mut pages[0][e.slot],
                        if e.case == Case::Both {
                            e.assigned.clone()
                        } else {
                            json!("")
                        },
                    );
                    place(pages, (p, s), moved, new_page, &e.key())?;
                }
            },
            Case::Hold(_) => unreachable!(),
        }
    }
    for bucket in ["items", "trash"] {
        for p in next["profiles"][bucket]
            .as_array_mut()
            .into_iter()
            .flatten()
        {
            if let Some(map) = p["assignments"].as_object_mut() {
                map.retain(|k, _| {
                    !matches!(
                        k.strip_prefix("btn:").and_then(|n| n.parse::<u8>().ok()),
                        Some(0..=9)
                    )
                });
            }
        }
    }
    next["layout_format"] = json!(FORMAT);
    // The result must save as well as the profile did before: a value the move makes refusable
    // stops it now. A profile that already did not save (an older app entry, say) is not the
    // move's doing and does not block it.
    for bucket in ["items", "trash"] {
        for (old, p) in list(&cfg["profiles"][bucket])
            .iter()
            .zip(list(&next["profiles"][bucket]))
        {
            if super::layout::check_saved(cfg, old, extra, is_current(cfg), rules).is_err() {
                continue;
            }
            super::layout::check_saved(&next, p, extra, true, rules).map_err(|err| {
                let why = match err {
                    DomainError::Rule { message, .. } => message,
                    other => format!("{other:?}"),
                };
                invalid(
                    "migration_blocked",
                    format!("profile {}: {why}", text(&p["id"])),
                )
            })?;
        }
    }
    verify(cfg, &next, &plan)
        .map_err(|why| DomainError::rule(Kind::Conflict, "migration_verify", why))?;
    Ok(next)
}

/// Every value of the first-home layouts and keys 1–10, as JSON text, with its count.
fn values(cfg: &Value, with_keys: bool) -> std::collections::BTreeMap<String, usize> {
    let mut counts = std::collections::BTreeMap::new();
    for bucket in ["items", "trash"] {
        for p in list(&cfg["profiles"][bucket]) {
            for v in list(&p["home_pages"])
                .iter()
                .flat_map(list)
                .filter(|v| !empty(v))
            {
                *counts.entry(format!("{}|{v}", text(&p["id"]))).or_default() += 1;
            }
            if with_keys {
                for slot in 0..10 {
                    if let Some(v) = p["assignments"].get(format!("btn:{slot}")) {
                        if v != "none" {
                            *counts.entry(format!("{}|{v}", text(&p["id"]))).or_default() += 1;
                        }
                    }
                }
            }
        }
    }
    counts
}

/// Check a migrated config against the original and its plan: no key 1–10 is left; every
/// value is kept exactly once (a value on both sides of a slot counts once); each covered
/// slot ends with the value the choice gave it; nothing else in the config changed.
pub fn verify(before: &Value, after: &Value, plan: &[Entry]) -> Result<(), String> {
    let mut expected = values(before, true);
    // A value on both sides counts once; a dropped value is gone on purpose.
    for e in plan
        .iter()
        .filter(|e| matches!(e.case, Case::Same | Case::Drop(_)))
    {
        let key = format!("{}|{}", e.profile, e.assigned);
        let n = expected.get_mut(&key).ok_or("lost a kept value")?;
        *n -= 1;
    }
    expected.retain(|_, n| *n > 0);
    if expected != values(after, false) {
        return Err("the moved values do not match the plan".into());
    }
    for bucket in ["items", "trash"] {
        let (old, new) = (
            list(&before["profiles"][bucket]),
            list(&after["profiles"][bucket]),
        );
        if old.len() != new.len() {
            return Err("profiles changed".into());
        }
        for (o, n) in old.iter().zip(new) {
            let strip = |p: &Value| {
                let mut p = p.clone();
                if let Some(m) = p.as_object_mut() {
                    m.remove("home_pages");
                    m.remove("assignments");
                }
                p
            };
            if strip(o) != strip(n) {
                return Err(format!(
                    "profile {} changed outside its layout",
                    text(&o["id"])
                ));
            }
            let keys = |p: &Value| -> Map<String, Value> {
                p["assignments"]
                    .as_object()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|(k, _)| {
                        !matches!(
                            k.strip_prefix("btn:").and_then(|n| n.parse::<u8>().ok()),
                            Some(0..=9)
                        )
                    })
                    .collect()
            };
            if keys(o) != keys(n)
                || n["assignments"]
                    .as_object()
                    .is_some_and(|m| m.len() != keys(n).len())
            {
                return Err(format!(
                    "profile {}: keys 11–14 changed or 1–10 remain",
                    text(&o["id"])
                ));
            }
            // Folders and later pages keep every value; only root slots may have filled.
            let (op, np) = (list(&o["home_pages"]), list(&n["home_pages"]));
            for (page, row) in op.iter().enumerate() {
                for (slot, v) in list(row).iter().enumerate() {
                    let now = &np[page][slot];
                    let planned = plan.iter().any(|e| {
                        e.profile == text(&o["id"])
                            && e.bucket == bucket
                            && page == 0
                            && e.slot == slot
                    });
                    if !empty(v) && v != now && !planned {
                        return Err(format!(
                            "profile {}: page {} key {} moved without a plan",
                            text(&o["id"]),
                            page + 1,
                            slot + 1
                        ));
                    }
                }
            }
            for e in plan
                .iter()
                .filter(|e| e.bucket == bucket && e.profile == text(&o["id"]))
            {
                let now = &np[0][e.slot];
                let ok = match e.case {
                    Case::Move | Case::Same => *now == e.assigned,
                    Case::NoneOverEmpty => empty(now),
                    Case::NoneOverItem => *now == e.item || empty(now),
                    Case::Both => *now == e.item || *now == e.assigned,
                    Case::Drop(_) => *now == e.item,
                    Case::Hold(_) => false,
                };
                if !ok {
                    return Err(format!(
                        "profile {} key {} did not end as planned",
                        e.profile,
                        e.slot + 1
                    ));
                }
            }
        }
    }
    let rest = |cfg: &Value| {
        let mut cfg = cfg.clone();
        if let Some(m) = cfg.as_object_mut() {
            m.remove("profiles");
            m.remove("layout_format");
        }
        cfg
    };
    if rest(before) != rest(after) || before["profiles"]["active"] != after["profiles"]["active"] {
        return Err("settings outside the profiles changed".into());
    }
    if format(after) != FORMAT {
        return Err("the format was not recorded".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    static SPECS: [crate::dashboard::domain::ActionSpec; 4] = [
        ("volume_up", "", true, false),
        ("none", "", true, false),
        ("profile:", "", true, false),
        ("page:", "", false, true),
    ];

    fn spec(a: &str) -> Option<&'static crate::dashboard::domain::ActionSpec> {
        SPECS
            .iter()
            .find(|s| a == s.0 || (s.0.ends_with(':') && a.starts_with(s.0)))
    }

    fn exists(cfg: &Value, id: &str) -> bool {
        list(&cfg["profiles"]["items"])
            .iter()
            .any(|p| p["id"] == id)
    }

    fn active(cfg: &Value) -> &Value {
        cfg
    }

    const RULES: Rules = Rules {
        clock_styles: &[],
        gif: None,
        actions: &[],
        action_spec: spec,
        is_media: |_| false,
        is_home_item: |id| matches!(id, "summary" | "limits" | "clock" | "stocks"),
        home_default: [""; 10],
        valid_app: |v| v["path"].is_string(),
        valid_icon: |_| false,
        active_profile: active,
        profile_exists: exists,
        valid_page: |id| matches!(id, 0 | 1 | 2 | 4 | 6 | 17),
    };

    fn row(items: &[(usize, Value)]) -> Value {
        let mut row = vec![json!(""); 10];
        for (i, v) in items {
            row[*i] = v.clone();
        }
        json!(row)
    }

    /// Every case of the plan table, in an active and a trashed profile.
    fn legacy() -> Value {
        let app = json!({"type":"app","path":"/Applications/Notes.app","name":"Notes"});
        let home = row(&[
            (0, json!("summary")),
            (1, json!("limits")),
            (2, json!("clock")),
            (3, app.clone()),
            (5, json!("stocks")),
        ]);
        json!({"profiles":{"active":"A","items":[
            {"id":"A","name":"A","home_pages":[home, row(&[])],"assignments":{
                "btn:0":"volume_up",   // both: over summary
                "btn:1":"none",        // none over an item
                "btn:3":app,           // same value
                "btn:4":"none",        // none over empty
                "btn:6":"profile:B",   // move
                "btn:10":"volume_up"}, // keys 11–14 stay
             "physical":{"phys:0":"volume_up"}},
            {"id":"B","name":"B","home_pages":[row(&[])],"assignments":{}}
        ],"trash":[
            {"id":"T","name":"T","home_pages":[row(&[(0, json!("clock"))])],"assignments":{"btn:0":"volume_up"}}
        ]}})
    }

    fn cases(cfg: &Value) -> Vec<(String, Case)> {
        entries(cfg, &RULES)
            .into_iter()
            .map(|e| (e.key(), e.case))
            .collect()
    }

    #[test]
    fn plan_names_each_case_and_holds_values_that_cannot_move() {
        let cfg = legacy();
        assert_eq!(
            cases(&cfg),
            vec![
                ("items:A:0".into(), Case::Both),
                ("items:A:1".into(), Case::NoneOverItem),
                ("items:A:3".into(), Case::Same),
                ("items:A:4".into(), Case::NoneOverEmpty),
                ("items:A:6".into(), Case::Move),
                ("trash:T:0".into(), Case::Both),
            ]
        );
        let mut bad = cfg.clone();
        bad["profiles"]["items"][0]["assignments"]["btn:6"] = json!("profile:gone");
        bad["profiles"]["items"][0]["assignments"]["btn:7"] = json!("warp_drive");
        bad["profiles"]["items"][0]["assignments"]["btn:8"] = json!({"type":"app"});
        bad["profiles"]["items"][0]["assignments"]["btn:9"] = json!("page:3");
        let held: Vec<_> = cases(&bad)
            .into_iter()
            .filter(|(_, c)| matches!(c, Case::Hold(_)))
            .collect();
        assert_eq!(
            held,
            vec![
                ("items:A:6".into(), Case::Hold("missing_profile")),
                ("items:A:7".into(), Case::Hold("unknown_action")),
                ("items:A:8".into(), Case::Hold("invalid_app")),
                ("items:A:9".into(), Case::Hold("invalid_page")),
            ]
        );
        let err = apply(&bad, &basis(&bad, false), &Map::new(), false, &RULES).unwrap_err();
        assert!(format!("{err:?}").contains("migration_blocked"));
        // A migrated config has nothing left to plan, unless an older OpenDeck wrote keys back.
        let mut done = cfg.clone();
        done["layout_format"] = json!(2);
        assert_eq!(
            entries(&done, &RULES).len(),
            6,
            "written back: offered again"
        );
        for bucket in ["items", "trash"] {
            for p in done["profiles"][bucket].as_array_mut().unwrap() {
                if let Some(m) = p["assignments"].as_object_mut() {
                    m.retain(|k, _| !crate::dashboard::domain::format::is_top_key(k));
                }
            }
        }
        assert!(entries(&done, &RULES).is_empty());
        let err = apply(&done, &basis(&done, false), &Map::new(), false, &RULES).unwrap_err();
        assert!(format!("{err:?}").contains("already_migrated"));
    }

    #[test]
    fn a_trashed_profile_drops_what_cannot_move_and_does_not_hold_up_the_move() {
        let mut cfg = legacy();
        // Only the trash holds values that cannot move; the active profiles are fine.
        cfg["profiles"]["items"][0]["assignments"] = json!({"btn:6": "volume_up"});
        cfg["profiles"]["trash"][0]["assignments"] =
            json!({"btn:0": "profile:gone", "btn:1": "page:3", "btn:2": "volume_up"});
        assert_eq!(
            cases(&cfg),
            vec![
                ("items:A:6".into(), Case::Move),
                ("trash:T:0".into(), Case::Drop("missing_profile")),
                ("trash:T:1".into(), Case::Drop("invalid_page")),
                ("trash:T:2".into(), Case::Move),
            ]
        );
        let shown = plan(&cfg, false, &RULES);
        assert_eq!(shown["entries"][1]["case"], "drop");
        assert_eq!(shown["entries"][1]["reason"], "missing_profile");
        let next = apply(&cfg, &basis(&cfg, false), &Map::new(), false, &RULES).unwrap();
        let t = &next["profiles"]["trash"][0];
        // The slot under a dropped value shows what it held; the movable one moved.
        assert_eq!(t["home_pages"][0][0], "clock");
        assert_eq!(t["home_pages"][0][1], "");
        assert_eq!(t["home_pages"][0][2], "volume_up");
        assert_eq!(t["assignments"], json!({}));
        // The same values in an active profile still hold the move.
        let mut active = cfg.clone();
        active["profiles"]["items"][0]["assignments"]["btn:7"] = json!("profile:gone");
        let err = apply(&active, &basis(&active, false), &Map::new(), false, &RULES).unwrap_err();
        assert!(format!("{err:?}").contains("migration_blocked"));
    }

    #[test]
    fn keys_written_back_into_a_migrated_config_move_the_same_way() {
        let mut cfg = legacy();
        cfg["layout_format"] = json!(2);
        cfg["profiles"]["items"][0]["home_pages"][0][6] = json!("volume_down");
        cfg["profiles"]["items"][0]["assignments"] =
            json!({"btn:4": "volume_up", "btn:10": "volume_up"});
        cfg["profiles"]["trash"][0]["assignments"] = json!({});
        assert_eq!(crate::dashboard::domain::format::leftovers(&cfg), 1);
        assert_eq!(cases(&cfg), vec![("items:A:4".into(), Case::Move)]);
        let next = apply(&cfg, &basis(&cfg, false), &Map::new(), false, &RULES).unwrap();
        let a = &next["profiles"]["items"][0];
        assert_eq!(a["home_pages"][0][4], "volume_up");
        // Layout actions placed after the first move are left as they are.
        assert_eq!(a["home_pages"][0][6], "volume_down");
        assert_eq!(a["assignments"], json!({"btn:10": "volume_up"}));
        assert_eq!(crate::dashboard::domain::format::leftovers(&next), 0);
        // Written back over an item the deck shows now: keeping the item moves the value away.
        let mut over = cfg.clone();
        over["profiles"]["items"][0]["assignments"]["btn:0"] = json!("profile:B");
        assert_eq!(cases(&over)[0], ("items:A:0".into(), Case::Both));
        let keep = resolve(&[("items:A:0", json!({"keep":"item","to":{"page":0,"slot":8}}))]);
        let next = apply(&over, &basis(&over, false), &keep, false, &RULES).unwrap();
        let a = &next["profiles"]["items"][0];
        assert_eq!(a["home_pages"][0][0], "summary");
        assert_eq!(a["home_pages"][0][8], "profile:B");
        // A written-back value that cannot move is removed, shown, not held: nothing can fix it.
        let mut bad = cfg.clone();
        bad["profiles"]["items"][0]["assignments"]["btn:5"] = json!("page:3");
        assert_eq!(
            cases(&bad),
            vec![
                ("items:A:4".into(), Case::Move),
                ("items:A:5".into(), Case::Drop("invalid_page")),
            ]
        );
        let next = apply(&bad, &basis(&bad, false), &Map::new(), false, &RULES).unwrap();
        assert_eq!(next["profiles"]["items"][0]["home_pages"][0][5], "stocks");
        assert_eq!(crate::dashboard::domain::format::leftovers(&next), 0);
        // A newer format is not touched.
        let mut newer = bad.clone();
        newer["layout_format"] = json!(3);
        assert!(entries(&newer, &RULES).is_empty());
        assert_eq!(crate::dashboard::domain::format::leftovers(&newer), 0);
        let err = apply(&newer, &basis(&newer, false), &Map::new(), false, &RULES).unwrap_err();
        assert!(format!("{err:?}").contains("format_newer"));
    }

    fn resolve(pairs: &[(&str, Value)]) -> Map<String, Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    #[test]
    fn apply_follows_each_choice_keeps_every_value_once_and_plans_nothing_after() {
        let cfg = legacy();
        let b = basis(&cfg, false);
        let choices = resolve(&[
            // volume_up takes key 1; Summary goes to key 8 (empty, not covered).
            (
                "items:A:0",
                json!({"keep":"assigned","to":{"page":0,"slot":7}}),
            ),
            // key 2 stays empty; Limits is kept on the second page.
            (
                "items:A:1",
                json!({"keep":"assigned","to":{"page":1,"slot":0}}),
            ),
            // trash: keep Clock, volume_up goes to a new page the user confirmed.
            (
                "trash:T:0",
                json!({"keep":"item","to":{"page":1,"slot":0},"new_page":true}),
            ),
        ]);
        let next = apply(&cfg, &b, &choices, false, &RULES).unwrap();
        let a = &next["profiles"]["items"][0];
        assert_eq!(
            a["home_pages"][0],
            json!([
                "volume_up",
                "",
                "clock",
                cfg["profiles"]["items"][0]["home_pages"][0][3],
                "",
                "stocks",
                "profile:B",
                "summary",
                "",
                ""
            ])
        );
        assert_eq!(a["home_pages"][1][0], "limits");
        assert_eq!(a["assignments"], json!({"btn:10":"volume_up"}));
        assert_eq!(a["physical"], json!({"phys:0":"volume_up"}));
        let t = &next["profiles"]["trash"][0];
        assert_eq!(
            (t["home_pages"][0][0].clone(), t["home_pages"][1][0].clone()),
            (json!("clock"), json!("volume_up"))
        );
        assert_eq!(t["assignments"], json!({}));
        assert!(entries(&next, &RULES).is_empty());
        assert!(verify(&cfg, &next, &entries(&cfg, &RULES)).is_ok());

        // "Show it again" drops the none and keeps Limits on key 2.
        let mut show = choices.clone();
        show.insert("items:A:1".into(), json!({"keep":"show"}));
        let next = apply(&cfg, &b, &show, false, &RULES).unwrap();
        assert_eq!(next["profiles"]["items"][0]["home_pages"][0][1], "limits");
    }

    #[test]
    fn apply_refuses_bad_destinations_and_the_verifier_catches_a_lost_value() {
        let cfg = legacy();
        let b = basis(&cfg, false);
        let base = [
            ("items:A:1", json!({"keep":"show"})),
            ("trash:T:0", json!({"keep":"item","to":{"page":0,"slot":9}})),
        ];
        for to in [
            json!({"page":0,"slot":2}), // taken
            json!({"page":0,"slot":6}), // empty now but covered by a moving key
            json!({"page":2,"slot":0}), // no such page, none confirmed
            json!({"page":0}),          // no slot
        ] {
            let mut r = resolve(&base);
            r.insert("items:A:0".into(), json!({"keep":"assigned","to":to}));
            let err = apply(&cfg, &b, &r, false, &RULES).unwrap_err();
            assert!(format!("{err:?}").contains("migration_destination"), "{to}");
        }
        // Two choices that pick the same slot: the second finds it taken.
        let mut r = resolve(&base);
        r.insert(
            "items:A:0".into(),
            json!({"keep":"assigned","to":{"page":1,"slot":0}}),
        );
        r.insert(
            "items:A:1".into(),
            json!({"keep":"assigned","to":{"page":1,"slot":0}}),
        );
        assert!(apply(&cfg, &b, &r, false, &RULES).is_err());
        // A profile that already did not save (here: an unknown id in another profile) is not
        // the move's doing: the move goes ahead and keeps it as it was.
        let mut broken = cfg.clone();
        broken["profiles"]["items"][1]["home_pages"][0][9] = json!("warp_drive");
        let mut r = resolve(&base);
        r.insert(
            "items:A:0".into(),
            json!({"keep":"item","to":{"page":1,"slot":3}}),
        );
        let next = apply(&broken, &basis(&broken, false), &r, false, &RULES).unwrap();
        assert_eq!(
            next["profiles"]["items"][1]["home_pages"][0][9],
            "warp_drive"
        );
        // The basis follows the config and the model.
        assert_ne!(basis(&cfg, true), b);

        let mut r = resolve(&base);
        r.insert(
            "items:A:0".into(),
            json!({"keep":"item","to":{"page":1,"slot":3}}),
        );
        let mut next = apply(&cfg, &b, &r, false, &RULES).unwrap();
        next["profiles"]["items"][0]["home_pages"][1][3] = json!("");
        assert!(verify(&cfg, &next, &entries(&cfg, &RULES)).is_err());
    }
}
