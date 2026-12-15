use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Read},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

struct Deck {
    child: Child,
    _dir: tempfile::TempDir,
    config: PathBuf,
}

impl Deck {
    fn start(port: u16, enabled: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.json");
        std::fs::write(
            &config,
            json!({
                "dashboard_web": {"enabled": enabled, "port": port},
                "device": {"vid": 65535, "pid": 65535, "interface": 0},
                "input_actions": {"btn:0":"page:3", "phys:0":"volume_up"},
                "outside_dashboard": 9,
            })
            .to_string(),
        )
        .unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_agentdeck"))
            .arg("--config")
            .arg(&config)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Self {
            child,
            _dir: dir,
            config,
        }
    }

    fn ready(&mut self) {
        let stdout = self.child.stdout.take().unwrap();
        let (send, recv) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let _ = send.send(BufReader::new(stdout).lines().next());
        });
        let line = recv
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(line.starts_with("dashboard: http://127.0.0.1:"), "{line}");
    }

    fn disk(&self) -> Value {
        serde_json::from_slice(&std::fs::read(&self.config).unwrap()).unwrap()
    }
}

impl Drop for Deck {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn available_port() -> u16 {
    TcpListener::bind(("127.0.0.1", 0))
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn request(
    port: u16,
    method: &str,
    path: &str,
    body: Option<&[u8]>,
    status: u16,
) -> ureq::Response {
    let req = ureq::request(method, &format!("http://127.0.0.1:{port}{path}"));
    let response = match if let Some(body) = body {
        req.send_bytes(body)
    } else {
        req.call()
    } {
        Ok(response) | Err(ureq::Error::Status(_, response)) => response,
        Err(err) => panic!("{method} {path}: {err}"),
    };
    assert_eq!(response.status(), status, "{method} {path}");
    assert_eq!(response.header("Cache-Control"), Some("no-store"));
    response
}

fn api(port: u16, method: &str, path: &str, body: Value, status: u16) -> Value {
    let bytes = (!body.is_null()).then(|| body.to_string());
    let response = request(
        port,
        method,
        path,
        bytes.as_deref().map(str::as_bytes),
        status,
    );
    assert_eq!(response.header("Content-Type"), Some("application/json"));
    response.into_json().unwrap()
}

fn get(port: u16, path: &str) -> Value {
    api(port, "GET", path, Value::Null, 200)
}

fn raw(port: u16, path: &str, host: &str, origin: &str) -> String {
    use std::io::Write;
    let mut conn = TcpStream::connect(("127.0.0.1", port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    write!(
        conn,
        "GET {path} HTTP/1.1\r\nHost: {host}\r\n{origin}Connection: close\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    conn.read_to_string(&mut response).unwrap();
    response
}

#[test]
fn ships_the_spa_and_rejects_escaping_the_asset_root() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    for (path, mime, bytes) in [
        (
            "/",
            "text/html; charset=utf-8",
            &include_bytes!("../dashboard_dist/index.html")[..],
        ),
        (
            "/settings?tab=device",
            "text/html; charset=utf-8",
            &include_bytes!("../dashboard_dist/index.html")[..],
        ),
        (
            "/assets/index-CVusOGhN.css",
            "text/css; charset=utf-8",
            &include_bytes!("../dashboard_dist/assets/index-CVusOGhN.css")[..],
        ),
        (
            "/assets/index-DkdtYhvb.js",
            "application/javascript; charset=utf-8",
            &include_bytes!("../dashboard_dist/assets/index-DkdtYhvb.js")[..],
        ),
    ] {
        let response = request(port, "GET", path, None, 200);
        assert_eq!(response.header("Content-Type"), Some(mime));
        let mut served = Vec::new();
        response.into_reader().read_to_end(&mut served).unwrap();
        assert_eq!(served, bytes);
    }
    request(port, "GET", "/assets/missing.js", None, 404);
    for path in [
        "/../config",
        "/assets/../../config.json",
        "/%2e%2e%2fconfig",
        "/..%5cconfig",
    ] {
        assert!(
            raw(port, path, &format!("127.0.0.1:{port}"), "").starts_with("HTTP/1.1 404"),
            "{path}"
        );
    }
    assert!(raw(port, "/", &format!("external.invalid:{port}"), "").starts_with("HTTP/1.1 403"));
    assert!(raw(
        port,
        "/",
        &format!("localhost:{port}"),
        "Origin: http://external.invalid\r\n"
    )
    .starts_with("HTTP/1.1 403"));
}

#[test]
fn settings_validate_persist_and_update_the_running_binary() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    assert_eq!(
        get(port, "/api/status"),
        json!({"ok":true,"app":"agentdeck"})
    );
    let settings = get(port, "/api/settings");
    assert_eq!(
        settings["schema"],
        serde_json::from_str::<Value>(include_str!("../src/dashboard/schema.json")).unwrap()
    );
    assert_eq!(settings["values"]["dashboard_web.port"], port);
    assert_eq!(settings["values"]["device_brightness"], 80);
    let revision = settings["revision"].as_u64().unwrap();
    let before = deck.disk();
    let invalid = api(
        port,
        "POST",
        "/api/settings",
        json!({"values":{
            "profiles.active":"B", "ui_lang":"fr","device.vid":65536,"device.pid":1.5,
            "debug_input":1,"hooks.hosts":[42],"machines":[{}],"market.portfolio":[false],
            "screensaver_min":-1,"sound.volume":"1","studio.host":null,"presentation.mic":true,
            "device_model":"D300","device_brightness":false
        }}),
        422,
    );
    let keys = invalid["errors"].as_object().unwrap();
    assert_eq!(keys.len(), 14);
    assert_eq!(keys["profiles.active"], "unknown setting");
    assert_eq!(keys["ui_lang"], "must be one of ['auto', 'ko', 'en']");
    assert_eq!(keys["machines"], "item 1 name: required");
    assert_eq!(keys["device.vid"], "must be <= 65535");
    assert_eq!(deck.disk(), before);
    for body in [&b"{"[..], b"[]", b"{}", b"{\"values\":[]}"] {
        assert_eq!(
            request(port, "POST", "/api/settings", Some(body), 400)
                .into_json::<Value>()
                .unwrap(),
            json!({"error":"expected {\"values\": {...}}"})
        );
    }
    let saved = api(
        port,
        "POST",
        "/api/settings",
        json!({"values":{
            "device_model":"D200X","ui_lang":"en","device_brightness":50,
            "d200x_wire.knob_base":19,"screensaver_scene":"fire","flow.enabled":true
        }}),
        200,
    );
    assert_eq!(saved["revision"], revision + 1);
    assert_eq!(saved["values"]["device_model"], "D200X");
    assert_eq!(saved["values"]["screensaver_scene"], "fire");
    assert_eq!(saved["schema"], settings["schema"]);
    let disk = deck.disk();
    assert_eq!(disk["device_model"], "D200X");
    assert_eq!(disk["device_brightness"], 50);
    assert_eq!(disk["d200x_wire"]["knob_base"], 19);
    assert_eq!(disk["flow"]["enabled"], true);
    assert_eq!(disk["profiles"], before["profiles"]);
    assert_eq!(disk["input_actions"], before["input_actions"]);
    assert_eq!(disk["outside_dashboard"], 9);
    let model = get(port, "/api/deck")["model"].clone();
    assert_eq!(
        model,
        json!({"model":"D200X","source":"manual","extra_inputs":true})
    );

    let mut edited = disk;
    edited["outside_dashboard"] = json!(99);
    edited["device_model"] = json!("D200");
    std::fs::write(&deck.config, edited.to_string()).unwrap();
    let saved = api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"device_brightness":100}}),
        200,
    );
    assert_eq!(saved["revision"], revision + 3);
    assert_eq!(saved["values"]["device_model"], "D200");
    assert_eq!(saved["values"]["device_brightness"], 100);
    assert_eq!(deck.disk()["outside_dashboard"], 99);
    assert_eq!(get(port, "/api/deck")["model"]["model"], "D200");
}

#[test]
fn disconnected_deck_and_profile_trash_lifecycle() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let state = get(port, "/api/deck");
    assert_eq!(state.as_object().unwrap().len(), 7);
    assert_eq!(
        state["live"],
        json!({
            "active_profile":"A","page":0,"connected":false,"model":"D200","model_source":"default",
            "scene":null,"saver_active":false
        })
    );
    assert_eq!(state["slots"].as_array().unwrap().len(), 14);
    assert_eq!(state["global_assignments"], json!({}));
    assert_eq!(
        state["model"],
        json!({"model":"D200","source":"default","extra_inputs":false})
    );
    assert_eq!(state["profiles"]["max_trash"], 5);
    assert_eq!(state["profiles"]["max_active"], 5);
    assert_eq!(
        get(port, "/api/deck/screen"),
        json!({"page":null,"page_name":null,"rev":0,"keys":[]})
    );
    assert_eq!(
        api(
            port,
            "GET",
            "/api/deck/screen/icon/13.png",
            Value::Null,
            404
        ),
        json!({"error":"not_found","message":"no icon 13"})
    );
    assert_eq!(
        api(
            port,
            "GET",
            "/api/deck/screen/icon/14.png",
            Value::Null,
            404
        )["message"],
        "no icon 14"
    );
    assert_eq!(
        api(
            port,
            "GET",
            "/api/deck/screen/icon/314.png",
            Value::Null,
            404
        ),
        json!({"error":"not found"})
    );
    assert_eq!(
        api(port, "GET", "/api/unknown", Value::Null, 404),
        json!({"error":"not found"})
    );
    assert_eq!(
        api(port, "GET", "/api/trash/A", Value::Null, 404),
        json!({"error":"not found"})
    );
    assert_eq!(
        api(port, "GET", "/api/profiles/Z", Value::Null, 404),
        json!({"error":"not_found"})
    );
    assert_eq!(
        api(port, "DELETE", "/api/profiles/A", Value::Null, 409)["error"],
        "last_profile"
    );
    assert_eq!(
        api(port, "POST", "/api/profiles/switch", json!({"id":"Z"}), 404)["error"],
        "not_found"
    );
    assert_eq!(
        api(port, "POST", "/api/profiles", json!({"source":"Z"}), 404)["message"],
        "no profile Z"
    );
    assert_eq!(
        api(port, "POST", "/api/profiles", json!({"name":" "}), 422)["error"],
        "empty_name"
    );
    assert_eq!(
        request(port, "POST", "/api/profiles", Some(b"[]"), 400)
            .into_json::<Value>()
            .unwrap(),
        json!({"error":"expected a JSON object"})
    );

    let copy = api(port, "POST", "/api/profiles", json!({"source":"A"}), 201);
    assert_eq!(
        copy["profile"],
        json!({"id":"B","name":"A copy","assignments":{"btn:0":"page:3"}})
    );
    api(
        port,
        "POST",
        "/api/profiles/B/rename",
        json!({"name":"  Work  "}),
        200,
    );
    assert_eq!(get(port, "/api/profiles/B")["name"], "Work");
    let invalid = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({
            "profile_id":"A","global_assignments":{"phys:0":"none"}
        }),
        422,
    );
    assert_eq!(invalid["errors"]["phys:0"], "slot not available on D200");
    assert_eq!(
        api(
            port,
            "PUT",
            "/api/deck/assignments",
            json!({"assignments":null}),
            422
        )["errors"]["_"],
        "assignments must be objects"
    );
    assert_eq!(
        api(
            port,
            "PUT",
            "/api/deck/assignments",
            json!({"profile_id":"Z"}),
            404
        )["error"],
        "not_found"
    );
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({
            "assignments":{"btn:0":"profile:B"},"global_assignments":{"phys:0":"volume_up"}
        }),
        200,
    );
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({
            "profile_id":"B","assignments":{"btn:0":"profile:B"}
        }),
        200,
    );
    let switched = api(port, "POST", "/api/profiles/switch", json!({"id":"B"}), 200);
    assert_eq!(switched["live"]["active_profile"], "B");
    assert_eq!(deck.disk()["profiles"]["active"], "B");
    assert_eq!(
        get(port, "/api/profiles/B/delete-plan"),
        json!({
            "assigned":["knob:1:press","A/btn:0","btn:0"],"trash_full":false,"oldest":null
        })
    );
    let deleted = api(port, "DELETE", "/api/profiles/B", Value::Null, 200);
    assert_eq!(deleted["live"]["active_profile"], "A");
    assert_eq!(deleted["profiles"]["trash"][0]["id"], "B");
    assert_eq!(
        deleted["profiles"]["items"][0]["assignments"]["btn:0"],
        "none"
    );
    let restored = api(port, "POST", "/api/profiles/B/restore", Value::Null, 200);
    assert_eq!(
        restored["profiles"]["items"][1]["assignments"]["btn:0"],
        "none"
    );
    api(port, "DELETE", "/api/profiles/B", Value::Null, 200);
    assert_eq!(
        api(port, "DELETE", "/api/trash/B", Value::Null, 200)["profiles"]["trash"],
        json!([])
    );
    assert_eq!(
        api(port, "DELETE", "/api/trash/B", Value::Null, 404)["message"],
        "no trashed profile B"
    );

    for id in ["B", "C", "D", "E", "F"] {
        assert_eq!(
            api(port, "POST", "/api/profiles", Value::Null, 201)["profile"]["id"],
            id
        );
        api(
            port,
            "DELETE",
            &format!("/api/profiles/{id}"),
            Value::Null,
            200,
        );
    }
    for _ in 0..4 {
        api(port, "POST", "/api/profiles", Value::Null, 201);
    }
    assert_eq!(
        api(port, "POST", "/api/profiles", Value::Null, 409)["error"],
        "limit"
    );
    assert_eq!(
        api(port, "POST", "/api/profiles/F/restore", Value::Null, 409)["error"],
        "limit"
    );
    assert_eq!(
        get(port, "/api/profiles/G/delete-plan"),
        json!({"assigned":[],"trash_full":true,"oldest":"B"})
    );
    assert_eq!(
        api(port, "DELETE", "/api/profiles/G", Value::Null, 409)["error"],
        "trash_full"
    );
    let confirmed = api(
        port,
        "DELETE",
        "/api/profiles/G?confirm_trash_full=true",
        Value::Null,
        200,
    );
    assert_eq!(confirmed["profiles"]["trash"][0]["id"], "C");
    assert_eq!(confirmed["profiles"]["trash"][4]["id"], "G");
}

fn frame(stream: &mut impl BufRead) -> Value {
    let mut line = String::new();
    stream.read_line(&mut line).unwrap();
    assert_eq!(line, "event: state\n");
    line.clear();
    stream.read_line(&mut line).unwrap();
    let data = serde_json::from_str(line.strip_prefix("data: ").unwrap()).unwrap();
    line.clear();
    stream.read_line(&mut line).unwrap();
    assert_eq!(line, "\n");
    data
}

#[test]
fn sse_frames_follow_live_changes_saves_and_keepalives() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let response = ureq::AgentBuilder::new()
        .timeout_read(Duration::from_secs(14))
        .build()
        .get(&format!("http://127.0.0.1:{port}/api/events"))
        .call()
        .unwrap();
    assert_eq!(
        response.header("Content-Type"),
        Some("text/event-stream; charset=utf-8")
    );
    assert_eq!(response.header("Cache-Control"), Some("no-store"));
    let mut stream = BufReader::new(response.into_reader());
    let initial = frame(&mut stream);
    assert_eq!(initial["live"], get(port, "/api/deck")["live"]);
    assert_eq!(initial["live"].as_object().unwrap().len(), 7);
    let seq = initial["seq"].as_u64().unwrap();
    api(port, "POST", "/api/profiles", Value::Null, 201);
    api(port, "POST", "/api/profiles/switch", json!({"id":"B"}), 200);
    let switched = frame(&mut stream);
    assert_eq!(switched["seq"], seq + 1);
    assert_eq!(switched["live"]["active_profile"], "B");
    api(port, "POST", "/api/profiles/switch", json!({"id":"B"}), 200);
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"device_model":"D200X"}}),
        200,
    );
    let model = frame(&mut stream);
    assert_eq!(model["seq"], seq + 2);
    assert_eq!(model["live"]["model"], "D200X");
    assert_eq!(model["live"]["model_source"], "manual");
    let bump = frame(&mut stream);
    assert_eq!(bump, json!({"seq":seq+3,"live":model["live"]}));
    api(
        port,
        "POST",
        "/api/settings",
        json!({"values":{"device_model":"D200X"}}),
        200,
    );
    assert_eq!(
        frame(&mut stream),
        json!({"seq":seq+4,"live":model["live"]})
    );
    api(
        port,
        "POST",
        "/api/settings",
        json!({"values":{"device_model":"invalid"}}),
        422,
    );
    let start = Instant::now();
    let mut keepalive = String::new();
    stream.read_line(&mut keepalive).unwrap();
    assert_eq!(keepalive, ": keepalive\n");
    assert!(start.elapsed() > Duration::from_secs(9));
}

#[test]
fn occupied_port_warns_once_and_disabled_mode_skips_binding() {
    let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = socket.local_addr().unwrap().port();
    for enabled in [true, false] {
        let mut deck = Deck::start(port, enabled);
        let started = Instant::now();
        while deck.disk()["profiles"].is_null() {
            assert!(started.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(20));
        }
        // Wait for another device-open cycle while the dashboard port remains occupied.
        thread::sleep(Duration::from_millis(2200));
        assert!(deck.child.try_wait().unwrap().is_none());
        deck.child.kill().unwrap();
        deck.child.wait().unwrap();
        let mut stderr = String::new();
        deck.child
            .stderr
            .take()
            .unwrap()
            .read_to_string(&mut stderr)
            .unwrap();
        assert!(stderr.contains("D200 not found"), "{stderr}");
        assert_eq!(
            stderr
                .matches("warning: dashboard web server unavailable on port")
                .count(),
            usize::from(enabled)
        );
    }
}

#[test]
fn settings_writes_merge_and_failed_writes_leave_the_live_config_intact() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let revision = get(port, "/api/settings")["revision"].as_u64().unwrap();
    thread::scope(|threads| {
        threads.spawn(|| {
            api(
                port,
                "POST",
                "/api/settings",
                json!({"values":{"device_model":"D200X"}}),
                200,
            );
        });
        threads.spawn(|| {
            api(
                port,
                "PUT",
                "/api/settings",
                json!({"values":{"device_brightness":100}}),
                200,
            );
        });
    });
    let saved = get(port, "/api/settings");
    assert_eq!(saved["revision"], revision + 2);
    assert_eq!(deck.disk()["device_brightness"], 100);
    assert_eq!(deck.disk()["device_model"], "D200X");

    std::fs::remove_file(&deck.config).unwrap();
    std::fs::create_dir(&deck.config).unwrap();
    let error = api(
        port,
        "POST",
        "/api/settings",
        json!({"values":{"device_model":"D200"}}),
        500,
    );
    assert!(error["error"]
        .as_str()
        .unwrap()
        .starts_with("could not write config: "));
    assert_eq!(get(port, "/api/settings"), saved);
    assert_eq!(get(port, "/api/deck")["model"]["model"], "D200X");
}
