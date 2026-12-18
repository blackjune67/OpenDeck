//! The dashboard: runtime assembly and the facade the rest of OpenDeck uses
//! (`Dashboard`, `Screen`, `web::start`, `Reply::unavailable`, the navigation checks).
//!
//! - `domain`: pure rules (profiles, layouts, navigation, settings)
//! - `application`: use cases and the ports they need (config store, app catalog)
//! - `adapters`: HTTP, the config file and the OS app catalog
//!
//! The web thread answers status, app and static requests itself; settings, profile and
//! deck requests come back here through the runtime queue and run in [`Dashboard::api`].

mod adapters;
mod application;
mod domain;
use adapters::http::reply::failure_reply;
pub use adapters::http::reply::Reply;
pub use adapters::http::router::ApiRequest;
use adapters::http::router::{endpoint, Endpoint};
pub use adapters::media::MediaFiles;
pub(crate) use domain::navigation::{reachable_exits, shared_navigation};

/// The layout format of a config (1 before the migration of keys 1–10 into the layout).
pub(crate) fn layout_format(cfg: &serde_json::Value) -> u64 {
    domain::migration::format(cfg)
}

/// The dashboard web server, under the path the runtime has always used.
pub mod web {
    #[cfg(test)]
    pub use super::adapters::http::server::Web;
    pub use super::adapters::http::server::{start, Live};
}

#[cfg(test)]
mod tests;

use crate::{
    app::{App, Page},
    deck,
};
use adapters::config_file::ConfigFile;
use application::service::{self, Done};
use domain::settings;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::PathBuf};

static SETTINGS_SCHEMA: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| {
    use crate::features::market::{MarketView, DEFAULT_INDICATORS, INDICATORS, SECTORS, VIEWS};
    let mut schema = settings::schema();
    for spec in schema.as_array_mut().unwrap() {
        match spec["path"].as_str().unwrap() {
            "market.views" => {
                spec["default"] = json!(VIEWS.map(MarketView::id));
                spec["options"] = json!(VIEWS.map(MarketView::id));
            }
            "market.sectors" => spec["default"] = json!(SECTORS),
            "market.macro" => {
                let ids = INDICATORS.map(|item| item.id);
                spec["default"] = json!(&ids[..DEFAULT_INDICATORS]);
                spec["options"] = json!(ids);
                spec["indicators"] = json!(INDICATORS);
            }
            _ => {}
        }
    }
    schema
});

fn settings_snapshot(app: &App, revision: u64) -> Value {
    let mut response = settings::snapshot(&SETTINGS_SCHEMA, &app.cfg, revision);
    let names: serde_json::Map<String, Value> = app.data.market
        [crate::features::market::MarketView::Portfolio as usize]
        .quotes
        .iter()
        .flatten()
        .filter(|q| !q.unavailable && !q.name.is_empty())
        .map(|q| (q.code.clone(), json!(q.name)))
        .collect();
    response["market_names"] = Value::Object(names);
    response
}

// The rest of OpenDeck, as the pure dashboard rules see it.
fn is_media(id: &str) -> bool {
    matches!(
        crate::controls::action(id, false),
        Some(crate::controls::Action::System(
            crate::controls::Job::Media(_)
        ))
    )
}

fn is_home_item(id: &str) -> bool {
    crate::app::HOME_ITEMS.iter().any(|item| item.0 == id)
        || crate::app::RETIRED_HOME_ITEMS.contains(&id)
}

fn valid_icon(icon: &str) -> bool {
    crate::apps::decode(icon).is_some()
}

static RULES: domain::Rules = domain::Rules {
    clock_styles: crate::presentation::clock::CHOICES,
    gif: Some((
        crate::features::wide_gif::STYLE,
        crate::features::wide_gif::FILE,
    )),
    actions: crate::controls::ACTIONS,
    action_spec: crate::controls::action_spec,
    is_media,
    is_home_item,
    home_default: crate::app::HOME_DEFAULT,
    valid_app: crate::apps::valid,
    valid_icon,
    active_profile: crate::controls::profile,
    profile_exists: crate::controls::profile_exists,
    valid_page: |id| crate::app::Page::try_from(id).is_ok(),
};

#[derive(Default)]
pub struct Screen {
    page: Option<u8>,
    /// 전송이 끝난 화면을 만들 때의 위치. 첫 전송 전과 연결이 끊긴 뒤에는 `None`이다.
    view: Option<Value>,
    page_name: Option<&'static str>,
    keys: Vec<Value>,
    revision: u64,
    key_revs: [u64; 14],
    icons: BTreeMap<u8, Vec<u8>>,
}

impl Screen {
    pub fn clear(&mut self) {
        self.page = None;
        self.view = None;
        self.page_name = None;
        self.keys.clear();
        self.icons.clear();
    }

    pub fn publish(
        &mut self,
        page: Page,
        view: Option<&crate::app::View>,
        en: bool,
        drawn: &deck::Tiles,
        wide: &deck::Wide,
        icons: BTreeMap<u8, Vec<u8>>,
    ) -> u64 {
        self.revision += 1;
        self.page = Some(page.id());
        self.view = view.map(crate::app::View::to_json);
        // 머신 상세는 지금 응답처럼 이름을 비워 둔다.
        self.page_name = match (page, en) {
            (Page::Home, false) => Some("홈"),
            (Page::Home, true) => Some("Home"),
            (Page::Summary, false) => Some("요약"),
            (Page::Summary, true) => Some("Summary"),
            (Page::Limits, false) => Some("한도"),
            (Page::Limits, true) => Some("Limits"),
            (Page::Machines, false) => Some("머신"),
            (Page::Machines, true) => Some("Machines"),
            (Page::Stocks, false) => Some("주식"),
            (Page::Stocks, true) => Some("Stocks"),
            (Page::MachineDetail, _) => None,
        };
        // The names come from the tiles the pictures were drawn from, covers included, so a
        // key's text never names something other than its picture.
        self.keys = crate::presentation::keys::drawn_keys(drawn, wide);
        for (i, key) in self.keys.iter_mut().enumerate() {
            let icon = icons.get(&(i as u8));
            if icon != self.icons.get(&(i as u8)) || self.key_revs[i] == 0 {
                self.key_revs[i] = self.revision;
            }
            key["icon"] = json!(icon.is_some());
            key["rev"] = json!(self.key_revs[i]);
        }
        self.icons = icons;
        self.revision
    }

    fn state(&self) -> Value {
        let rev = if self.page.is_some() {
            self.revision
        } else {
            0
        };
        json!({"page": self.page, "page_name": self.page_name, "rev": rev, "keys": self.keys, "view": self.view})
    }

    /// 지금 화면의 키 그림. `rev`를 주면 그 키의 현재 판과 같을 때만 돌려준다.
    /// 어긋나면 다른 화면의 그림을 보내지 않고 409로 최신 화면을 다시 받게 한다.
    fn icon(&self, index: u8, rev: Option<u64>) -> Reply {
        let current = self.key_revs.get(index as usize).copied().unwrap_or(0);
        if let Some(rev) = rev {
            if self.page.is_none() || rev != current {
                return Reply::json(
                    409,
                    json!({"error": "stale_icon", "message": format!("icon {index} is now rev {current}"), "rev": current}),
                );
            }
        }
        match self.icons.get(&index) {
            Some(icon) => Reply::bytes(200, icon.clone(), "image/png"),
            None => Reply::json(
                404,
                json!({"error": "not_found", "message": format!("no icon {index}")}),
            ),
        }
    }
}

pub struct Dashboard {
    file: ConfigFile,
    // Counts config changes for the dashboard (saves and external edits). Runtime state, not a rule.
    revision: u64,
    // Save bases answered to the browser are `{digest}.{session}.{generation}`. The digest
    // (domain) covers the profile's content; the generation, kept only in memory, tells a
    // profile recreated under a freed id from the one the browser read. After a restart the
    // session differs and only the content is compared.
    session: String,
    generations: BTreeMap<String, u64>,
    next_generation: u64,
    pub screen: Screen,
    pub live: web::Live,
}

impl Dashboard {
    /// `media` is the folder for profile GIFs (see `integrations::wide_gif::store::root`).
    pub fn new(path: PathBuf, media: PathBuf, cfg: &mut Value) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let mut dashboard = Self {
            file: ConfigFile::new(path),
            revision: 0,
            session: format!("{:x}", (nanos as u64) ^ u64::from(std::process::id())),
            generations: BTreeMap::new(),
            next_generation: 0,
            screen: Screen::default(),
            live: web::Live::with_media(MediaFiles::new(
                crate::integrations::wide_gif::store::Store::new(media),
            )),
        };
        let original = cfg.clone();
        domain::profile::normalize(cfg, &RULES);
        if *cfg != original {
            if let Err(err) = dashboard.save(cfg) {
                eprintln!("warning: could not migrate deck profiles: {err:#}");
            }
        }
        dashboard
    }

    pub fn refresh(&mut self, cfg: &mut Value) -> bool {
        let Some(Ok(mut disk)) = self.file.changed() else {
            return false;
        };
        domain::profile::normalize(&mut disk, &RULES);
        *cfg = disk;
        self.revision += 1;
        true
    }

    pub fn save(&mut self, cfg: &Value) -> anyhow::Result<()> {
        self.file.write(cfg)?;
        self.revision += 1;
        Ok(())
    }

    /// 기기 위치의 버전을 맞춘다. 화면을 만들거나 상태를 게시하기 전에 부른다.
    pub fn sync_view(&self, app: &mut App, connected: bool) {
        app.sync_view(connected, self.revision);
    }

    pub fn publish(&self, app: &mut App, connected: bool) {
        self.sync_view(app, connected);
        self.live
            .market
            .set_enabled(app.cfg["market"]["enabled"] == true);
        self.live.update(
            live_state(app, connected),
            crate::features::usage::providers::codex::enabled(&app.cfg),
            crate::features::usage::providers::agy::host(&app.cfg),
        );
    }

    pub fn api(&mut self, mut req: ApiRequest, app: &mut App, connected: bool) -> (Reply, bool) {
        if let Err(reply) = self.open_base(&mut req, app) {
            return (reply, false);
        }
        match endpoint(&req) {
            Endpoint::Settings => (
                Reply::json(200, settings_snapshot(app, self.revision)),
                false,
            ),
            Endpoint::SaveSettings => {
                let Some(patch) = req.body["values"].as_object() else {
                    return (
                        Reply::json(400, json!({"error": "expected {\"values\": {...}}"})),
                        false,
                    );
                };
                match service::update_settings(&SETTINGS_SCHEMA, &mut self.file, &app.cfg, patch) {
                    Err(failure) => (failure_reply(failure, false), false),
                    Ok(cfg) => {
                        self.revision += 1;
                        app.cfg = cfg;
                        (
                            Reply::json(200, settings_snapshot(app, self.revision)),
                            true,
                        )
                    }
                }
            }
            Endpoint::Deck => {
                self.sync_view(app, connected);
                (Reply::json(200, self.state(app, connected)), false)
            }
            Endpoint::Screen => (Reply::json(200, self.screen.state()), false),
            Endpoint::ScreenIcon(index) => {
                let reply = match index {
                    Some(i) => self.screen.icon(i, req.rev),
                    None => Reply::not_found(),
                };
                (reply, false)
            }
            Endpoint::NotFound => (Reply::not_found(), false),
            Endpoint::MigrationPlan => {
                let extra = crate::controls::has_extra_inputs(&app.cfg);
                (
                    Reply::json(200, domain::migration::plan(&app.cfg, extra, &RULES)),
                    false,
                )
            }
            Endpoint::Migrate => {
                let extra = crate::controls::has_extra_inputs(&app.cfg);
                match service::migrate(&mut self.file, &app.cfg, &req.body, extra, &RULES) {
                    Err(failure) => (failure_reply(failure, false), false),
                    Ok((cfg, backup)) => {
                        self.revision += 1;
                        let previous = std::mem::replace(&mut app.cfg, cfg);
                        app.reconcile_view(&previous);
                        self.live.assignments_changed();
                        self.sync_view(app, connected);
                        let mut state = self.state(app, connected);
                        state["backup"] = json!(backup);
                        (Reply::json(200, state), false)
                    }
                }
            }
            Endpoint::Profile(command) => {
                // A single profile read answers a missing id with a bare code, unlike the commands.
                let bare_not_found = matches!(command, domain::profile::Command::Get(_));
                let assignments = matches!(command, domain::profile::Command::SaveAssignments(_));
                let extra = crate::controls::has_extra_inputs(&app.cfg);
                let reply = match service::run_profile_command(
                    &mut self.file,
                    &mut adapters::media::Folders(&self.live.media),
                    &app.cfg,
                    command,
                    extra,
                    &RULES,
                ) {
                    Err(failure) => failure_reply(failure, bare_not_found),
                    Ok(Done::Read(value)) => Reply::json(200, value),
                    Ok(Done::State { saved, created }) => {
                        if let Some(cfg) = saved {
                            self.revision += 1;
                            let previous = std::mem::replace(&mut app.cfg, cfg);
                            app.reconcile_view(&previous);
                            if assignments && previous != app.cfg {
                                self.live.assignments_changed();
                            }
                        }
                        self.sync_view(app, connected);
                        if let Some(id) = created.as_ref().and_then(|p| p["id"].as_str()) {
                            self.next_generation += 1;
                            self.generations.insert(id.to_owned(), self.next_generation);
                        }
                        let mut state = self.state(app, connected);
                        if let Some(created) = created {
                            state["profile"] = created;
                            Reply::json(201, state)
                        } else {
                            Reply::json(200, state)
                        }
                    }
                };
                (reply, false)
            }
        }
    }

    fn generation(&self, id: &str) -> u64 {
        self.generations.get(id).copied().unwrap_or(0)
    }

    /// Turn the browser's save base back into the content digest the rules check, refusing
    /// a base read from an earlier profile under the same id.
    fn open_base(&self, req: &mut ApiRequest, app: &App) -> Result<(), Reply> {
        if req.method != tiny_http::Method::Put || req.path != "/api/deck/assignments" {
            return Ok(());
        }
        let Some(token) = req.body["base_token"].as_str() else {
            return Ok(());
        };
        // `{digest}.{session}.{generation}.f{format}`; pages from before the format part
        // read a format-1 config.
        let parts: Vec<&str> = token.split('.').collect();
        let (digest, session, generation, format) = match parts.as_slice() {
            [d, s, g] => (*d, *s, *g, 1),
            [d, s, g, f] => (
                *d,
                *s,
                *g,
                f.strip_prefix('f')
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0),
            ),
            _ => return Ok(()),
        };
        // A draft started before the layout migration cannot be re-applied on the new
        // format: it must be reloaded, not merged.
        if format != domain::migration::format(&app.cfg) {
            return Err(Reply::json(
                409,
                json!({"error": "format_changed", "message": "the layout format changed since this page loaded; reload it"}),
            ));
        }
        let id = req.body["profile_id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| app.cfg["profiles"]["active"].as_str().unwrap_or_default());
        if session == self.session && generation != self.generation(id).to_string() {
            return Err(Reply::json(
                409,
                json!({"error": "profile_replaced", "message": format!("profile {id} was deleted and created again")}),
            ));
        }
        req.body["base_token"] = json!(digest);
        Ok(())
    }

    fn state(&self, app: &App, connected: bool) -> Value {
        let live = live_state(app, connected);
        let extra = live["model"] == "D200X";
        let mut state = domain::profile::describe(&app.cfg, extra, &RULES);
        state["model"] =
            json!({"model": live["model"], "source": live["model_source"], "extra_inputs": extra});
        state["live"] = live;
        state["revision"] = json!(self.revision);
        state["wide_gif"] = wide_gif_state(app);
        if let Some(tokens) = state["profiles"]["base_tokens"].as_object_mut() {
            for (id, token) in tokens.iter_mut() {
                let digest = token.as_str().unwrap_or_default();
                *token = json!(format!(
                    "{digest}.{}.{}.f{}",
                    self.session,
                    self.generation(id),
                    domain::migration::format(&app.cfg)
                ));
            }
        }
        state
    }
}

/// Whether the active profile's GIF plays. A missing or broken file shows the classic clock.
fn wide_gif_state(app: &App) -> Value {
    let Some((profile, file)) = app.wide_gif_wanted() else {
        return Value::Null;
    };
    let state = app
        .data
        .wide_gif
        .as_ref()
        .filter(|loaded| loaded.profile == profile && loaded.file == file)
        .map_or("loading", crate::features::wide_gif::Loaded::state);
    json!({"profile": profile, "file": file, "state": state})
}

fn live_state(app: &App, connected: bool) -> Value {
    let (model, model_source) = crate::controls::model_info(&app.cfg);
    json!({
        "active_profile": app.cfg["profiles"]["active"], "page": app.nav().page.id(),
        "connected": connected, "model": model, "model_source": model_source,
        "view": if connected { app.view().map(crate::app::View::to_json) } else { None },
        // Connection only, so polling does not send a new frame every time the numbers move.
        "machines": app.data.machines.iter().map(|m| json!({
            "name": m.name, "state": m.state(),
            "reason": m.reason().map(crate::integrations::ssh::Reason::code),
        })).collect::<Vec<_>>(),
    })
}
