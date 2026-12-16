use super::{ApiRequest, Reply};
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
use tiny_http::{Header, Method, Request, Response, Server};

const INDEX: &[u8] = include_bytes!("../../dashboard_dist/index.html");
const CSS: &[u8] = include_bytes!("../../dashboard_dist/assets/index.css");
const JS: &[u8] = include_bytes!("../../dashboard_dist/assets/index.js");
const KEEPALIVE: Duration = Duration::from_secs(10);
const MAX_BODY: u64 = 4 * 1024 * 1024;

type Frame = Arc<String>;

#[derive(Default)]
struct Bus {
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
        let frame = self.frame();
        // Retire clients that stop reading rather than holding up the deck loop.
        self.listeners
            .retain(|_, tx| tx.try_send(frame.clone()).is_ok());
    }
}

#[derive(Clone, Default)]
pub struct Live(Arc<Mutex<Bus>>);

impl Live {
    pub fn update(&self, live: Value) {
        let mut bus = self.0.lock().unwrap();
        if bus.live != live {
            bus.live = live;
            bus.publish();
        }
    }

    pub fn bump(&self) {
        self.0.lock().unwrap().publish();
    }

    fn subscribe(&self) -> Subscription {
        let (tx, rx) = mpsc::sync_channel(64);
        let mut bus = self.0.lock().unwrap();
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
        self.live.0.lock().unwrap().listeners.remove(&self.id);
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
                            let _ = serve(req, &events, port, &*dispatch);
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
        self.live.0.lock().unwrap().listeners.clear();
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
    if method == Method::Get && path == "/api/events" {
        return events(req, live.subscribe());
    }
    let reply = if method == Method::Get && path == "/api/status" {
        Reply::json(200, json!({"ok": true, "app": "agentdeck"}))
    } else if method == Method::Get && path == "/api/apps" {
        Reply::json(200, json!(crate::apps::catalog()))
    } else if path == "/api/settings"
        || ["/api/apps/", "/api/deck", "/api/profiles", "/api/trash"]
            .iter()
            .any(|prefix| path.starts_with(prefix))
    {
        let mut body = json!({});
        if matches!(method, Method::Post | Method::Put | Method::Delete)
            && (path != "/api/settings" || method != Method::Delete)
        {
            let mut data = Vec::new();
            req.as_reader().take(MAX_BODY + 1).read_to_end(&mut data)?;
            let error = if path == "/api/settings" {
                "expected {\"values\": {...}}"
            } else {
                "expected a JSON object"
            };
            if data.len() as u64 > MAX_BODY {
                return send(req, Reply::json(413, json!({"error": "request too large"})));
            }
            if !data.is_empty() {
                match serde_json::from_slice::<Value>(&data) {
                    Ok(value) if value.is_object() => body = value,
                    _ => return send(req, Reply::json(400, json!({"error": error}))),
                }
            }
        }
        if method == Method::Post && path == "/api/apps/pick" {
            let key = crate::apps::pick(crate::util::text(&body["path"]));
            return send(
                req,
                Reply::json(if key.is_some() { 200 } else { 404 }, json!(key)),
            );
        }
        if method == Method::Post && path == "/api/apps/missing" {
            let missing: Vec<_> = crate::util::list(&body["paths"])
                .iter()
                .filter_map(Value::as_str)
                .filter(|p| !crate::apps::installed(p))
                .collect();
            return send(req, Reply::json(200, json!(missing)));
        }
        let confirm_trash_full = form_urlencoded::parse(query.as_bytes())
            .filter(|(key, val)| key == "confirm_trash_full" && !val.is_empty())
            .last()
            .is_some_and(|(_, val)| matches!(val.as_ref(), "1" | "true"));
        dispatch(ApiRequest {
            method,
            path: path.into(),
            body,
            confirm_trash_full,
        })
    } else if method == Method::Get && !path.starts_with("/api/") {
        static_site(path)
    } else {
        Reply::not_found()
    };
    send(req, reply)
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
