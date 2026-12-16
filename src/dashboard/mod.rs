mod profiles;
pub(crate) use profiles::{reachable_exits, shared_navigation};
mod settings;
pub mod web;

#[cfg(test)]
mod tests;

use crate::{deck, App};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::PathBuf, time::SystemTime};
use tiny_http::Method;

pub struct ApiRequest {
    method: Method,
    path: String,
    body: Value,
    confirm_trash_full: bool,
}

pub struct Reply {
    status: u16,
    body: Vec<u8>,
    mime: &'static str,
}

impl Reply {
    fn bytes(status: u16, body: Vec<u8>, mime: &'static str) -> Self {
        Self { status, body, mime }
    }

    fn json(status: u16, body: Value) -> Self {
        Self::bytes(status, body.to_string().into_bytes(), "application/json")
    }

    fn not_found() -> Self {
        Self::json(404, json!({"error": "not found"}))
    }

    pub fn unavailable() -> Self {
        Self::json(503, json!({"error": "deck runtime unavailable"}))
    }
}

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
    path: PathBuf,
    signature: Option<(SystemTime, u64)>,
    revision: u64,
    pub screen: Screen,
    pub live: web::Live,
}

impl Dashboard {
    pub fn new(path: PathBuf, cfg: &mut Value) -> Self {
        let mut dashboard = Self {
            path,
            signature: None,
            revision: 0,
            screen: Screen::default(),
            live: web::Live::default(),
        };
        dashboard.signature = dashboard.signature();
        let original = cfg.clone();
        profiles::normalize(cfg);
        if *cfg != original {
            if let Err(err) = dashboard.save(cfg) {
                eprintln!("warning: could not migrate deck profiles: {err:#}");
            }
        }
        dashboard
    }

    fn signature(&self) -> Option<(SystemTime, u64)> {
        let stat = fs::metadata(&self.path).ok()?;
        Some((stat.modified().ok()?, stat.len()))
    }

    pub fn refresh(&mut self, cfg: &mut Value) -> bool {
        let signature = self.signature();
        if signature.is_none() || signature == self.signature {
            return false;
        }
        self.signature = signature;
        let Ok(mut disk) = crate::load_config(&self.path) else {
            return false;
        };
        profiles::normalize(&mut disk);
        *cfg = disk;
        self.revision += 1;
        true
    }

    pub fn save(&mut self, cfg: &Value) -> anyhow::Result<()> {
        use std::io::Write;
        let parent = self.path.parent().filter(|p| !p.as_os_str().is_empty());
        let mut tmp = tempfile::NamedTempFile::new_in(parent.unwrap_or(std::path::Path::new(".")))?;
        if let Ok(stat) = fs::metadata(&self.path) {
            tmp.as_file().set_permissions(stat.permissions())?;
        }
        serde_json::to_writer_pretty(&mut tmp, cfg)?;
        tmp.write_all(b"\n")?;
        tmp.persist(&self.path)?;
        self.signature = self.signature();
        self.revision += 1;
        Ok(())
    }

    pub fn publish(&self, app: &App, product: &str, connected: bool) {
        self.live.update(live_state(app, product, connected));
    }

    pub fn api(
        &mut self,
        req: ApiRequest,
        app: &mut App,
        product: &str,
        connected: bool,
    ) -> (Reply, bool) {
        match (&req.method, req.path.as_str()) {
            (Method::Get, "/api/settings") => (
                Reply::json(200, settings::snapshot(&app.cfg, self.revision)),
                false,
            ),
            (Method::Post | Method::Put, "/api/settings") => {
                let Some(patch) = req.body["values"].as_object() else {
                    return (
                        Reply::json(400, json!({"error": "expected {\"values\": {...}}"})),
                        false,
                    );
                };
                let errors = settings::validate_patch(patch);
                if !errors.is_empty() {
                    return (
                        Reply::json(422, json!({"error": "invalid", "errors": errors})),
                        false,
                    );
                }
                let mut cfg = app.cfg.clone();
                settings::apply(&mut cfg, patch);
                if let Err(err) = self.save(&cfg) {
                    return (write_error(err), false);
                }
                app.cfg = cfg;
                (
                    Reply::json(200, settings::snapshot(&app.cfg, self.revision)),
                    true,
                )
            }
            (Method::Get, "/api/deck") => {
                (Reply::json(200, self.state(app, product, connected)), false)
            }
            (Method::Get, "/api/deck/screen") => (Reply::json(200, self.screen.state()), false),
            (Method::Get, path) if path.starts_with("/api/deck/screen/icon/") => {
                let index = path
                    .strip_prefix("/api/deck/screen/icon/")
                    .unwrap()
                    .strip_suffix(".png")
                    .filter(|s| (1..=2).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()))
                    .and_then(|s| s.parse::<u8>().ok());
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
            _ => {
                let mut cfg = app.cfg.clone();
                let reply = match profiles::route(
                    &req,
                    &mut cfg,
                    crate::controls::model(product, &app.cfg),
                ) {
                    Ok(profiles::Outcome::Read(reply)) | Err(reply) => reply,
                    Ok(profiles::Outcome::State { save, created }) => {
                        if save {
                            if let Err(err) = self.save(&cfg) {
                                return (write_error(err), false);
                            }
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
        let mut state = profiles::describe(&app.cfg, extra);
        state["model"] =
            json!({"model": live["model"], "source": live["model_source"], "extra_inputs": extra});
        state["live"] = live;
        state["revision"] = json!(self.revision);
        state
    }
}

fn write_error(err: anyhow::Error) -> Reply {
    Reply::json(
        500,
        json!({"error": format!("could not write config: {err}")}),
    )
}

fn live_state(app: &App, product: &str, connected: bool) -> Value {
    let (model, model_source) = crate::controls::model_info(product, &app.cfg);
    json!({
        "active_profile": app.cfg["profiles"]["active"], "page": app.page,
        "connected": connected, "model": model, "model_source": model_source,
        "scene": null, "saver_active": false,
    })
}
