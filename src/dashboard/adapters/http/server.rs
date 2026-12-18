//! The dashboard's HTTP server (tiny_http): loopback-only request checks, body limits,
//! the embedded single-page app, the SSE stream, and the app catalog calls that the web
//! thread answers itself. Everything else goes to the runtime through `dispatch`.

use super::reply::Reply;
use super::router::{
    api_route, body_error, confirm_trash_full, icon_rev, reads_body, web_route, ApiRequest,
    ApiRoute, WebRoute,
};
use crate::dashboard::adapters::app_catalog::SystemApps;
use crate::dashboard::application::ports::AppCatalog;
use crate::dashboard::application::service;
use crate::dashboard::domain::text;
use percent_encoding::percent_decode_str;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddrV4},
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use tiny_http::{Header, Request, Response, Server};

const INDEX: &[u8] = include_bytes!("../../../../dashboard_dist/index.html");
const CSS: &[u8] = include_bytes!("../../../../dashboard_dist/assets/index.css");
const JS: &[u8] = include_bytes!("../../../../dashboard_dist/assets/index.js");
const KEEPALIVE: Duration = Duration::from_secs(10);
const MAX_BODY: u64 = 4 * 1024 * 1024;

// Render the finite gallery once. No per-client animation work or timers.
fn clock_preview(path: &str) -> Reply {
    use crate::{deck, locale, presentation::clock};
    use std::sync::LazyLock;
    static PREVIEWS: LazyLock<HashMap<String, Vec<u8>>> = LazyLock::new(|| {
        let mut previews = HashMap::new();
        let Ok(renderer) = deck::Renderer::new() else {
            return previews;
        };
        let sample = chrono::NaiveDate::from_ymd_opt(2026, 7, 24)
            .unwrap()
            .and_hms_milli_opt(10, 8, 24, 800)
            .unwrap();
        for style in clock::STYLES {
            for lang in ["ko", "en"] {
                let mut face = clock::draw(style, sample);
                locale::render(&mut deck::Tiles::new(), &mut face, lang == "en");
                if let Ok(png) = renderer.wide(&face) {
                    previews.insert(format!("/api/clocks/{lang}/{style}.png"), png);
                }
            }
        }
        previews
    });
    PREVIEWS.get(path).map_or_else(Reply::not_found, |png| {
        Reply::bytes(200, png.clone(), "image/png")
    })
}

type Frame = Arc<String>;

#[derive(Default)]
struct Bus {
    codex_enabled: bool,
    agy_host: Option<String>,
    live: Value,
    seq: u64,
    next_id: u64,
    listeners: HashMap<u64, SyncSender<Frame>>,
}

impl Bus {
    fn frame(&self) -> Frame {
        Arc::new(format!(
            "event: state\ndata: {}\n\n",
            json!({"seq": self.seq, "live": self.live})
        ))
    }

    fn publish(&mut self) {
        self.seq += 1;
        self.broadcast(self.frame());
    }

    fn broadcast(&mut self, frame: Frame) {
        // Retire clients that stop reading rather than holding up the deck loop.
        self.listeners
            .retain(|_, tx| tx.try_send(frame.clone()).is_ok());
    }
}

#[derive(Clone, Default)]
pub struct Live {
    bus: Arc<Mutex<Bus>>,
    pub market: Arc<crate::integrations::market::Market>,
    pub usage: Arc<crate::features::usage::UsageService>,
    pub media: Arc<crate::dashboard::adapters::media::MediaFiles>,
}

impl Live {
    pub fn with_media(media: crate::dashboard::adapters::media::MediaFiles) -> Self {
        Self {
            media: Arc::new(media),
            ..Self::default()
        }
    }

    pub fn update(&self, live: Value, codex_enabled: bool, agy_host: Option<&str>) {
        let mut bus = self.bus.lock().unwrap();
        bus.codex_enabled = codex_enabled;
        bus.agy_host = agy_host.map(str::to_owned);
        if bus.live != live {
            bus.live = live;
            bus.publish();
        }
    }

    pub fn bump(&self) {
        self.bus.lock().unwrap().publish();
    }

    pub fn screen_changed(&self) {
        self.notify("event: screen\ndata: {}\n\n");
    }

    pub fn assignments_changed(&self) {
        self.notify("event: assignments\ndata: {}\n\n");
    }

    fn notify(&self, event: &str) {
        let mut bus = self.bus.lock().unwrap();
        if !bus.listeners.is_empty() {
            bus.broadcast(Arc::new(event.into()));
        }
    }

    fn subscribe(&self) -> Subscription {
        let (tx, rx) = mpsc::sync_channel(64);
        let mut bus = self.bus.lock().unwrap();
        let id = bus.next_id;
        bus.next_id += 1;
        tx.try_send(bus.frame()).unwrap();
        bus.listeners.insert(id, tx);
        Subscription {
            live: self.clone(),
            id,
            rx,
        }
    }
}

struct Subscription {
    live: Live,
    id: u64,
    rx: Receiver<Frame>,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.live.bus.lock().unwrap().listeners.remove(&self.id);
    }
}

fn events(req: Request, stream: Subscription) -> io::Result<()> {
    // tiny_http's regular response writer buffers short chunks. Write and
    // flush each SSE frame explicitly so the browser receives it immediately.
    let mut writer = req.into_writer();
    writer.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-store\r\nConnection: keep-alive\r\nTransfer-Encoding: chunked\r\n\r\n")?;
    loop {
        let frame = match stream.rx.recv_timeout(KEEPALIVE) {
            Ok(frame) => frame,
            Err(RecvTimeoutError::Timeout) => Arc::new(": keepalive\n\n".into()),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        write!(writer, "{:x}\r\n{}\r\n", frame.len(), frame)?;
        writer.flush()?;
    }
    writer.write_all(b"0\r\n\r\n")?;
    writer.flush()
}

pub struct Web {
    server: Arc<Server>,
    live: Live,
    worker: Option<JoinHandle<()>>,
}

impl Web {
    pub fn start(
        port: u16,
        live: Live,
        dispatch: impl Fn(ApiRequest) -> Reply + Send + Sync + 'static,
    ) -> anyhow::Result<Self> {
        let server = Arc::new(
            Server::http(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port))
                .map_err(anyhow::Error::from_boxed)?,
        );
        let accept = server.clone();
        let dispatch = Arc::new(dispatch);
        let events = live.clone();
        let worker = thread::Builder::new()
            .name("dashboard-web".into())
            .spawn(move || {
                for req in accept.incoming_requests() {
                    let dispatch = dispatch.clone();
                    let events = events.clone();
                    let port = accept.server_addr().to_ip().unwrap().port();
                    let _ = thread::Builder::new()
                        .name("dashboard-http".into())
                        .spawn(move || {
                            let _ = serve(req, &events, port, &SystemApps, &*dispatch);
                        });
                }
            })?;
        Ok(Self {
            server,
            live,
            worker: Some(worker),
        })
    }

    pub fn addr(&self) -> std::net::SocketAddr {
        self.server.server_addr().to_ip().unwrap()
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        self.server.unblock();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.live.bus.lock().unwrap().listeners.clear();
    }
}

fn options(cfg: &Value) -> Result<Option<u16>, &Value> {
    let web = &cfg["dashboard_web"];
    if web["enabled"] == false {
        return Ok(None);
    }
    match web.get("port") {
        None => Ok(Some(8765)),
        Some(value) => value
            .as_u64()
            .and_then(|p| u16::try_from(p).ok())
            .map(Some)
            .ok_or(value),
    }
}

pub fn start(
    cfg: &Value,
    live: Live,
    dispatch: impl Fn(ApiRequest) -> Reply + Send + Sync + 'static,
) -> Option<Web> {
    let port = match options(cfg) {
        Ok(port) => port?,
        Err(value) => {
            eprintln!("warning: dashboard web server unavailable on port {value}: invalid port");
            return None;
        }
    };
    match Web::start(port, live, dispatch) {
        Ok(web) => {
            println!("dashboard: http://{}/", web.addr());
            Some(web)
        }
        Err(err) => {
            eprintln!("warning: dashboard web server unavailable on port {port}: {err}");
            None
        }
    }
}

fn static_site(path: &str) -> Reply {
    let missing = || Reply::bytes(404, b"not found".to_vec(), "text/plain; charset=utf-8");
    let Ok(decoded) = percent_decode_str(path).decode_utf8() else {
        return missing();
    };
    if decoded.contains(['\\', '\0']) {
        return missing();
    }
    let mut parts = Vec::new();
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.pop().is_none() => return missing(),
            ".." => {}
            _ => parts.push(part),
        }
    }
    let (data, mime) = match parts.as_slice() {
        ["assets", "index.css"] => (CSS, "text/css; charset=utf-8"),
        ["assets", "index.js"] => (JS, "application/javascript; charset=utf-8"),
        ["index.html"] => (INDEX, "text/html; charset=utf-8"),
        _ if !decoded.rsplit('/').next().unwrap_or_default().contains('.') => {
            (INDEX, "text/html; charset=utf-8")
        }
        _ => return missing(),
    };
    Reply::bytes(200, data.to_vec(), mime)
}

fn serve(
    mut req: Request,
    live: &Live,
    port: u16,
    apps: &impl AppCatalog,
    dispatch: &dyn Fn(ApiRequest) -> Reply,
) -> io::Result<()> {
    let header = |name: &'static str| {
        req.headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.as_str())
    };
    // Limit browser access to loopback authorities, including DNS rebinding
    // and cross-origin requests with a simple (non-preflighted) body.
    let local = |host: &str| {
        ["localhost", "127.0.0.1"].iter().any(|h| {
            host.eq_ignore_ascii_case(&format!("{h}:{port}"))
                || (port == 80 && host.eq_ignore_ascii_case(h))
        })
    };
    if header("Host").is_some_and(|host| !local(host))
        || header("Origin").is_some_and(|origin| {
            origin
                .strip_prefix("http://")
                .zip(header("Host"))
                .is_none_or(|(a, b)| !a.eq_ignore_ascii_case(b))
        })
    {
        return send(req, Reply::json(403, json!({"error": "forbidden"})));
    }

    let url = req.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let method = req.method().clone();
    let reply = match web_route(&method, path) {
        WebRoute::Events => return events(req, live.subscribe()),
        WebRoute::Status => Reply::json(200, json!({"ok": true, "app": "opendeck"})),
        WebRoute::ClockPreview => clock_preview(path),
        WebRoute::Media => super::media::handle(&method, path, req.as_reader(), &live.media),
        WebRoute::Apps => Reply::json(
            200,
            json!(apps
                .list()
                .into_iter()
                .map(|(path, group)| json!({"path": path, "group": group}))
                .collect::<Vec<_>>()),
        ),
        WebRoute::MarketSectors => Reply::json(200, live.market.sectors()),
        WebRoute::Codex => {
            let enabled = live.bus.lock().unwrap().codex_enabled;
            let status = if enabled {
                std::env::var_os("HOME")
                    .map(|home| live.usage.codex_status(std::path::Path::new(&home)))
                    .unwrap_or_else(|| json!({"state":"missing"}))
            } else {
                json!({"state":"off"})
            };
            Reply::json(200, status)
        }
        WebRoute::Static => static_site(path),
        WebRoute::NotFound => Reply::not_found(),
        WebRoute::Agy => {
            let target = live.bus.lock().unwrap().agy_host.clone();
            let status = target.map_or_else(
                || json!({"state":"off"}),
                |host| live.usage.agy_status(&host),
            );
            Reply::json(200, status)
        }
        WebRoute::Api => {
            let mut body = json!({});
            if reads_body(&method, path) {
                let mut data = Vec::new();
                req.as_reader().take(MAX_BODY + 1).read_to_end(&mut data)?;
                if data.len() as u64 > MAX_BODY {
                    return send(req, Reply::json(413, json!({"error": "request too large"})));
                }
                let parsed = if data.is_empty() {
                    Ok(None)
                } else {
                    match serde_json::from_slice::<Value>(&data) {
                        Ok(value) if value.is_object() => Ok(Some(value)),
                        _ => Err(()),
                    }
                };
                // The raw body may hold a password (install-key): clear it before going on.
                data.fill(0);
                match parsed {
                    Ok(Some(value)) => body = value,
                    Ok(None) => {}
                    Err(()) => {
                        return send(req, Reply::json(400, json!({"error": body_error(path)})))
                    }
                }
            }
            match api_route(&method, path) {
                ApiRoute::ControlPermission => control_permission(&method, &body),
                ApiRoute::Claude => {
                    let action = if method == tiny_http::Method::Put {
                        match body["action"].as_str() {
                            Some(a @ ("connect" | "disconnect")) => Some(a),
                            _ => {
                                return send(
                                    req,
                                    Reply::json(400, json!({"error":"invalid action"})),
                                )
                            }
                        }
                    } else {
                        None
                    };
                    match crate::claude_statusline::connection::handle(action) {
                        Ok(status) => Reply::json(200, status),
                        Err(_) => Reply::json(409, json!({"error":"Claude settings unavailable"})),
                    }
                }
                ApiRoute::PickApp => {
                    let key = apps.pick(text(&body["path"]));
                    Reply::json(if key.is_some() { 200 } else { 404 }, json!(key))
                }
                ApiRoute::MissingApps => {
                    let paths = body["paths"]
                        .as_array()
                        .map(Vec::as_slice)
                        .unwrap_or_default();
                    Reply::json(200, json!(service::missing_apps(apps, paths)))
                }
                ApiRoute::MachineCheck | ApiRoute::MachineTrust | ApiRoute::MachineInstallKey => {
                    machines(api_route(&method, path), &mut body)
                }
                ApiRoute::Runtime => dispatch(ApiRequest {
                    method,
                    path: path.into(),
                    body,
                    confirm_trash_full: confirm_trash_full(query),
                    rev: icon_rev(query),
                }),
            }
        }
    };
    send(req, reply)
}

fn control_permission(method: &tiny_http::Method, body: &Value) -> Reply {
    use crate::system::control_permission as permission;
    if *method == tiny_http::Method::Put {
        if body == &json!({"action":"request"}) {
            permission::request();
        } else if body == &json!({"action":"settings"}) {
            if !permission::open_settings() {
                return Reply::json(503, json!({"error":"System Settings unavailable"}));
            }
        } else {
            return Reply::json(400, json!({"error":"invalid action"}));
        }
    }
    Reply::json(
        200,
        json!({
            "granted": permission::granted(),
            "pane": permission::pane(),
            "packaged": permission::packaged(),
        }),
    )
}

/// SSH checks, host trust and the one-time key install, one at a time. The password is taken
/// out of the body and wiped after use.
fn machines(route: ApiRoute, body: &mut Value) -> Reply {
    use crate::integrations::ssh;
    let mut password = match body.get_mut("password").map(Value::take) {
        Some(Value::String(p)) => p,
        _ => String::new(),
    };
    let Ok(_one) = ssh::BUSY.try_lock() else {
        ssh::wipe(&mut password);
        return Reply::json(409, json!({"error": "busy"}));
    };
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    let target = text(&body["ssh"]).trim().to_owned();
    let reply = match (route, home) {
        (ApiRoute::MachineCheck, _) => Reply::json(200, ssh::check(&target, body["mole"] == true)),
        (_, None) => Reply::json(500, json!({"error": "HOME is unavailable"})),
        (ApiRoute::MachineTrust, Some(home)) => {
            let (status, answer) = ssh::trust(&target, text(&body["fingerprint"]), &home);
            Reply::json(status, answer)
        }
        (_, Some(home)) => {
            let (status, answer) = ssh::install_key(&target, std::mem::take(&mut password), &home);
            Reply::json(status, answer)
        }
    };
    ssh::wipe(&mut password);
    reply
}

fn send(req: Request, reply: Reply) -> io::Result<()> {
    req.respond(
        Response::from_data(reply.body)
            .with_status_code(reply.status)
            .with_header(Header::from_bytes("Content-Type", reply.mime).unwrap())
            .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stalled_subscriber_is_retired_while_other_screens_keep_flowing() {
        let live = Live::default();
        let stalled = live.subscribe();
        let active = live.subscribe();
        active.rx.try_recv().unwrap();
        for _ in 0..100 {
            live.screen_changed();
            assert!(active.rx.try_recv().unwrap().starts_with("event: screen"));
        }
        assert_eq!(live.bus.lock().unwrap().listeners.len(), 1);
        drop(stalled);
        drop(active);
        assert!(live.bus.lock().unwrap().listeners.is_empty());
        assert!(live
            .subscribe()
            .rx
            .try_recv()
            .unwrap()
            .starts_with("event: state"));
    }

    #[test]
    fn default_dashboard_is_enabled_on_port_8765() {
        assert_eq!(options(&json!({})), Ok(Some(8765)));
        assert_eq!(options(&json!({"dashboard_web": {}})), Ok(Some(8765)));
        assert_eq!(
            options(&json!({"dashboard_web": {"port": 9876}})),
            Ok(Some(9876))
        );
        assert_eq!(
            options(&json!({"dashboard_web": {"enabled": false}})),
            Ok(None)
        );
        assert_eq!(
            options(&json!({"dashboard_web": {"port": 65536}})),
            Err(&json!(65536))
        );
    }
}
