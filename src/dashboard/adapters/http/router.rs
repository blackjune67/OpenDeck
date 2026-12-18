//! Every dashboard route, in one place. The web thread answers some requests itself
//! ([`WebRoute`], [`ApiRoute`]); the rest go to the device runtime's queue as an
//! [`ApiRequest`], where [`endpoint`] names what to run.

use crate::dashboard::domain::profile::Command;
use crate::dashboard::domain::text;
use serde_json::Value;
use tiny_http::Method;

/// A request for the device runtime.
pub struct ApiRequest {
    pub(crate) method: Method,
    pub(crate) path: String,
    pub(crate) body: Value,
    pub(crate) confirm_trash_full: bool,
    /// `?rev=` of a screen icon request: the key revision the browser expects.
    pub(crate) rev: Option<u64>,
}

/// How the web thread handles a request, before any body is read.
#[derive(Debug, PartialEq, Eq)]
pub enum WebRoute {
    /// The SSE stream of live state.
    Events,
    Status,
    MarketSectors,
    Codex,
    Agy,
    ClockPreview,
    /// The installed app list.
    Apps,
    /// The wide key's GIF: raw bytes, not JSON, converted on this thread.
    Media,
    /// A JSON API call: read the body, then see [`api_route`].
    Api,
    /// The embedded single-page app.
    Static,
    NotFound,
}

pub fn web_route(method: &Method, path: &str) -> WebRoute {
    let get = *method == Method::Get;
    if get && path == "/api/events" {
        WebRoute::Events
    } else if get && path == "/api/status" {
        WebRoute::Status
    } else if get && path == "/api/market/sectors" {
        WebRoute::MarketSectors
    } else if get && path == "/api/codex" {
        WebRoute::Codex
    } else if get && path == "/api/agy" {
        WebRoute::Agy
    } else if get && path.starts_with("/api/clocks/") {
        WebRoute::ClockPreview
    } else if get && path == "/api/apps" {
        WebRoute::Apps
    } else if super::media::is_media(path) {
        WebRoute::Media
    } else if path == "/api/settings"
        || path == "/api/claude"
        || path == "/api/control-permission"
        || [
            "/api/apps/",
            "/api/deck",
            "/api/profiles",
            "/api/trash",
            "/api/machines/",
        ]
        .iter()
        .any(|prefix| path.starts_with(prefix))
    {
        // Unknown paths under these prefixes still have their body checked and are
        // answered 404 by the runtime.
        WebRoute::Api
    } else if get && !path.starts_with("/api/") {
        WebRoute::Static
    } else {
        WebRoute::NotFound
    }
}

/// Whether an API request's body is read and must be a JSON object: every write except
/// DELETE /api/settings.
pub fn reads_body(method: &Method, path: &str) -> bool {
    matches!(method, Method::Post | Method::Put | Method::Delete)
        && (path != "/api/settings" || *method != Method::Delete)
}

/// The 400 message for a body that is not a JSON object.
pub fn body_error(path: &str) -> &'static str {
    if path == "/api/settings" {
        "expected {\"values\": {...}}"
    } else {
        "expected a JSON object"
    }
}

/// Which API calls the web thread answers itself (app lookups are slow and must not hold
/// up the device loop) and which go to the runtime.
#[derive(Debug, PartialEq, Eq)]
pub enum ApiRoute {
    ControlPermission,
    Claude,
    PickApp,
    MissingApps,
    /// SSH checks block for up to 25 seconds and the key install carries a password: both
    /// stay on this request's own thread and never enter the runtime queue.
    MachineCheck,
    MachineTrust,
    MachineInstallKey,
    Runtime,
}

pub fn api_route(method: &Method, path: &str) -> ApiRoute {
    match (method, path) {
        (Method::Get | Method::Put, "/api/control-permission") => ApiRoute::ControlPermission,
        (Method::Get | Method::Put, "/api/claude") => ApiRoute::Claude,
        (Method::Post, "/api/apps/pick") => ApiRoute::PickApp,
        (Method::Post, "/api/apps/missing") => ApiRoute::MissingApps,
        (Method::Post, "/api/machines/check") => ApiRoute::MachineCheck,
        (Method::Post, "/api/machines/trust") => ApiRoute::MachineTrust,
        (Method::Post, "/api/machines/install-key") => ApiRoute::MachineInstallKey,
        _ => ApiRoute::Runtime,
    }
}

/// `confirm_trash_full`: the last non-empty value decides, and only "1" or "true" confirm.
pub fn confirm_trash_full(query: &str) -> bool {
    form_urlencoded::parse(query.as_bytes())
        .filter(|(key, val)| key == "confirm_trash_full" && !val.is_empty())
        .last()
        .is_some_and(|(_, val)| matches!(val.as_ref(), "1" | "true"))
}

/// `rev`: the last value that parses as a key revision.
pub fn icon_rev(query: &str) -> Option<u64> {
    form_urlencoded::parse(query.as_bytes())
        .filter(|(key, _)| key == "rev")
        .last()
        .and_then(|(_, val)| val.parse().ok())
}

/// What the runtime runs for a request.
pub enum Endpoint<'a> {
    Settings,
    SaveSettings,
    Deck,
    Screen,
    /// A key icon of the current screen; `None` when the path does not name one.
    ScreenIcon(Option<u8>),
    Profile(Command<'a>),
    /// GET /api/deck/migration: the preview of moving keys 1–10 into the layout.
    MigrationPlan,
    /// POST /api/deck/migration: apply it with the user's choices.
    Migrate,
    NotFound,
}

pub fn endpoint(req: &ApiRequest) -> Endpoint<'_> {
    use Method::*;
    match (&req.method, req.path.as_str()) {
        (Get, "/api/settings") => Endpoint::Settings,
        (Post | Put, "/api/settings") => Endpoint::SaveSettings,
        (Get, "/api/deck") => Endpoint::Deck,
        (Get, "/api/deck/screen") => Endpoint::Screen,
        (Get, "/api/deck/migration") => Endpoint::MigrationPlan,
        (Post, "/api/deck/migration") => Endpoint::Migrate,
        (Get, path) if path.starts_with("/api/deck/screen/icon/") => Endpoint::ScreenIcon(
            path.strip_prefix("/api/deck/screen/icon/")
                .unwrap()
                .strip_suffix(".png")
                .filter(|s| (1..=2).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))
                .and_then(|s| s.parse::<u8>().ok()),
        ),
        _ => profile_command(req).map_or(Endpoint::NotFound, Endpoint::Profile),
    }
}

fn profile_command(req: &ApiRequest) -> Option<Command<'_>> {
    use Method::*;
    let body = &req.body;
    let field = |key: &str| text(&body[key]);
    let path: Vec<_> = req.path.split('/').collect();
    Some(match (&req.method, path.as_slice()) {
        (Put, ["", "api", "deck", "assignments"]) => Command::SaveAssignments(body),
        (Post, ["", "api", "profiles"]) => Command::Create {
            source: field("source"),
            name: field("name"),
        },
        (Post, ["", "api", "profiles", "switch"]) => Command::Switch(field("id")),
        (Post, ["", "api", "profiles", id, "rename"]) if !id.is_empty() => Command::Rename {
            id,
            name: field("name"),
        },
        (Get, ["", "api", "profiles", id, "delete-plan"]) if !id.is_empty() => {
            Command::DeletePlan(id)
        }
        (Delete, ["", "api", "profiles", id]) if !id.is_empty() => Command::Delete {
            id,
            confirmed: req.confirm_trash_full,
        },
        (Get, ["", "api", "profiles", id]) if !id.is_empty() => Command::Get(id),
        (Post, ["", "api", "profiles", id, "restore"]) if !id.is_empty() => Command::Restore(id),
        (Delete, ["", "api", "trash", id]) if !id.is_empty() => Command::Purge(id),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_routes_keep_the_runtime_catch_all_for_api_prefixes() {
        use Method::*;
        assert_eq!(web_route(&Get, "/api/events"), WebRoute::Events);
        assert_eq!(web_route(&Post, "/api/events"), WebRoute::NotFound);
        assert_eq!(web_route(&Get, "/api/apps"), WebRoute::Apps);
        assert_eq!(web_route(&Post, "/api/apps"), WebRoute::NotFound);
        for path in [
            "/api/apps/pick",
            "/api/deck/nope",
            "/api/profilesX",
            "/api/trash",
            "/api/settings",
        ] {
            assert_eq!(web_route(&Get, path), WebRoute::Api, "{path}");
        }
        assert_eq!(web_route(&Get, "/assets/index.js"), WebRoute::Static);
        assert_eq!(web_route(&Post, "/api/media/wide-gif/A"), WebRoute::Media);
        assert_eq!(web_route(&Get, "/api/media/wide-gif/A"), WebRoute::Media);
        assert_eq!(web_route(&Post, "/"), WebRoute::NotFound);
        assert!(reads_body(&Delete, "/api/profiles/A"));
        assert!(!reads_body(&Delete, "/api/settings"));
        assert!(!reads_body(&Get, "/api/deck"));
    }

    #[test]
    fn trash_confirmation_takes_the_last_non_empty_value() {
        assert!(confirm_trash_full("confirm_trash_full=true"));
        assert!(confirm_trash_full(
            "confirm_trash_full=&confirm_trash_full=1&confirm_trash_full="
        ));
        assert!(!confirm_trash_full(
            "confirm_trash_full=1&confirm_trash_full=0"
        ));
        assert!(!confirm_trash_full("confirm_trash_full=yes"));
        assert!(!confirm_trash_full(""));
    }
}
