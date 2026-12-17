//! The dashboard: runtime assembly and the facade the rest of agentdeck uses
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
pub(crate) use domain::navigation::{reachable_exits, shared_navigation};

/// The dashboard web server, under the path the runtime has always used.
pub mod web {
    #[cfg(test)]
    pub use super::adapters::http::server::Web;
    pub use super::adapters::http::server::{start, Live};
}

#[cfg(test)]
mod tests;

use crate::{deck, App};
use adapters::config_file::ConfigFile;
use application::service::{self, Done};
use domain::settings;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::PathBuf};

// The rest of agentdeck, as the pure dashboard rules see it.
fn is_media(id: &str) -> bool {
    matches!(
        crate::controls::action(id, false),
        Some(crate::controls::Action::System(
            crate::controls::Job::Media(_)
        ))
    )
}

fn is_home_item(id: &str) -> bool {
    crate::HOME_ITEMS.iter().any(|item| item.0 == id)
}

fn valid_icon(icon: &str) -> bool {
    crate::apps::decode(icon).is_some()
}

static RULES: domain::Rules = domain::Rules {
    actions: crate::controls::ACTIONS,
    action_spec: crate::controls::action_spec,
    is_media,
    is_home_item,
    home_default: crate::HOME_DEFAULT,
    valid_app: crate::apps::valid,
    valid_icon,
    active_profile: crate::controls::profile,
    profile_exists: crate::controls::profile_exists,
};

#[derive(Default)]
pub struct Screen {
    page: Option<u8>,
    page_name: Option<&'static str>,
    keys: Vec<Value>,
    revision: u64,
    key_revs: [u64; 14],
    icons: BTreeMap<u8, Vec<u8>>,
}

impl Screen {
    pub fn clear(&mut self) {
        self.page = None;
        self.page_name = None;
        self.keys.clear();
        self.icons.clear();
    }

    pub fn publish(
        &mut self,
        page: u8,
        en: bool,
        original: &deck::Tiles,
        icons: BTreeMap<u8, Vec<u8>>,
    ) {
        self.revision += 1;
        self.page = Some(page);
        self.page_name = match (page, en) {
            (0, false) => Some("홈"),
            (0, true) => Some("Home"),
            (1, false) => Some("요약"),
            (1, true) => Some("Summary"),
            (2, false) => Some("한도"),
            (2, true) => Some("Limits"),
            (3, false) => Some("작업 현황"),
            (3, true) => Some("Agents"),
            (4, false) => Some("머신"),
            (4, true) => Some("Machines"),
            (6, false) => Some("주식"),
            (6, true) => Some("Stocks"),
            (16, false) => Some("워크트리"),
            (16, true) => Some("Worktrees"),
            _ => None,
        };
        self.keys = crate::screen_keys(original);
        for (i, key) in self.keys.iter_mut().enumerate() {
            let icon = icons.get(&(i as u8));
            if icon != self.icons.get(&(i as u8)) || self.key_revs[i] == 0 {
                self.key_revs[i] = self.revision;
            }
            key["icon"] = json!(icon.is_some());
            key["rev"] = json!(self.key_revs[i]);
        }
        self.icons = icons;
    }

    fn state(&self) -> Value {
        let rev = if self.page.is_some() {
            self.revision
        } else {
            0
        };
        json!({"page": self.page, "page_name": self.page_name, "rev": rev, "keys": self.keys})
    }
}

pub struct Dashboard {
    file: ConfigFile,
    // Counts config changes for the dashboard (saves and external edits). Runtime state, not a rule.
    revision: u64,
    pub screen: Screen,
    pub live: web::Live,
}

impl Dashboard {
    pub fn new(path: PathBuf, cfg: &mut Value) -> Self {
        let mut dashboard = Self {
            file: ConfigFile::new(path),
            revision: 0,
            screen: Screen::default(),
            live: web::Live::default(),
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

    pub fn publish(&self, app: &App, product: &str, connected: bool) {
        self.live.update(
            live_state(app, product, connected),
            crate::limits::codex_enabled(&app.cfg),
        );
    }

    pub fn api(
        &mut self,
        req: ApiRequest,
        app: &mut App,
        product: &str,
        connected: bool,
    ) -> (Reply, bool) {
        match endpoint(&req) {
            Endpoint::Settings => (
                Reply::json(200, settings::snapshot(&app.cfg, self.revision)),
                false,
            ),
            Endpoint::SaveSettings => {
                let Some(patch) = req.body["values"].as_object() else {
                    return (
                        Reply::json(400, json!({"error": "expected {\"values\": {...}}"})),
                        false,
                    );
                };
                match service::update_settings(&mut self.file, &app.cfg, patch) {
                    Err(failure) => (failure_reply(failure, false), false),
                    Ok(cfg) => {
                        self.revision += 1;
                        app.cfg = cfg;
                        (
                            Reply::json(200, settings::snapshot(&app.cfg, self.revision)),
                            true,
                        )
                    }
                }
            }
            Endpoint::Deck => (Reply::json(200, self.state(app, product, connected)), false),
            Endpoint::Screen => (Reply::json(200, self.screen.state()), false),
            Endpoint::ScreenIcon(index) => {
                let reply = match index {
                    Some(i) => match self.screen.icons.get(&i) {
                        Some(icon) => Reply::bytes(200, icon.clone(), "image/png"),
                        None => Reply::json(
                            404,
                            json!({"error": "not_found", "message": format!("no icon {i}")}),
                        ),
                    },
                    None => Reply::not_found(),
                };
                (reply, false)
            }
            Endpoint::NotFound => (Reply::not_found(), false),
            Endpoint::Profile(command) => {
                // A single profile read answers a missing id with a bare code, unlike the commands.
                let bare_not_found = matches!(command, domain::profile::Command::Get(_));
                let extra = crate::controls::model(product, &app.cfg);
                let reply = match service::run_profile_command(
                    &mut self.file,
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
                            crate::reconcile_view(app, &previous);
                        }
                        let mut state = self.state(app, product, connected);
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

    fn state(&self, app: &App, product: &str, connected: bool) -> Value {
        let live = live_state(app, product, connected);
        let extra = live["model"] == "D200X";
        let mut state = domain::profile::describe(&app.cfg, extra, &RULES);
        state["model"] =
            json!({"model": live["model"], "source": live["model_source"], "extra_inputs": extra});
        state["live"] = live;
        state["revision"] = json!(self.revision);
        state
    }
}

fn live_state(app: &App, product: &str, connected: bool) -> Value {
    let (model, model_source) = crate::controls::model_info(product, &app.cfg);
    json!({
        "active_profile": app.cfg["profiles"]["active"], "page": app.page,
        "connected": connected, "model": model, "model_source": model_source,
        "scene": null, "saver_active": false,
    })
}
