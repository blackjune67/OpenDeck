//! Pure dashboard rules: profiles, home layouts, navigation and settings.
//!
//! No I/O, no HTTP and no runtime types. Facts owned by the rest of OpenDeck (the action
//! table, home shortcuts, app and icon validation) come in through [`Rules`], which
//! `dashboard/mod.rs` wires to `crate::controls`, `crate::apps` and the home constants, so
//! they are not copied here.

pub mod error;
pub mod format;
pub mod layout;
pub mod migration;
pub mod navigation;
pub mod profile;
pub mod settings;

use serde_json::Value;

/// `(id, label, directional, prefix)`, the shape of `controls::ACTIONS`.
pub type ActionSpec = (&'static str, &'static str, bool, bool);

/// What the rules need to know about the rest of OpenDeck.
pub struct Rules {
    pub clock_styles: &'static [&'static str],
    /// The clock style that plays a GIF instead, and the file name a profile then records.
    pub gif: Option<(&'static str, &'static str)>,
    /// Every action, in display order.
    pub actions: &'static [ActionSpec],
    /// The spec of an action value such as `page:3`.
    pub action_spec: fn(&str) -> Option<&'static ActionSpec>,
    /// Media keys may sit on a home page.
    pub is_media: fn(&str) -> bool,
    /// Built-in home shortcuts (summary, limits, …).
    pub is_home_item: fn(&str) -> bool,
    /// The home row a legacy config is migrated to.
    pub home_default: [&'static str; 10],
    /// The format check for an app key. An app that is not installed can still be valid.
    pub valid_app: fn(&Value) -> bool,
    /// The format check for a folder icon (a 196×196 PNG).
    pub valid_icon: fn(&str) -> bool,
    /// The active profile of a config.
    pub active_profile: fn(&Value) -> &Value,
    /// Whether a config has an active (not trashed) profile with this id.
    pub profile_exists: fn(&Value, &str) -> bool,
    /// Whether `page:N` names a screen of the deck.
    pub valid_page: fn(u8) -> bool,
}

// The same semantics as crate::util::{list, text}, kept here so the domain does not
// depend on a module that also does I/O.
pub(crate) fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

pub(crate) fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
