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
        Self::with_commands(port, enabled, &[])
    }

    fn with_commands(port: u16, enabled: bool, commands: &[(&str, &str)]) -> Self {
        Self::spawn(port, enabled, commands, false)
    }

    /// 임시 폴더를 HOME으로 쓴다. Codex 상태가 실제 계정 파일을 읽지 않는다.
    fn with_home(port: u16) -> Self {
        Self::spawn(port, true, &[], true)
    }

    fn spawn(port: u16, enabled: bool, commands: &[(&str, &str)], home: bool) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.json");
        std::fs::write(
            &config,
            json!({
                "dashboard_web": {"enabled": enabled, "port": port},
                "device": {"vid": 65535, "pid": 65535, "interface": 0},
                "input_actions": {"btn:0":"page:3", "phys:0":"volume_up"},
                "outside_dashboard": 9,
                // 없앤 작업 현황·워크트리 설정. 읽지도 지우지도 않는다.
                "agent_source": "hooks",
                "hooks": {"hosts": [null]},
                "studio": {"enabled": true, "host": "studio-host"},
                // 동작하지 않아 없앤 화면 보호기·소리·Flow·Higgsfield 설정. 마찬가지로 그대로 둔다.
                "screensaver_min": 10, "screensaver_scene": "fire", "aquarium_fish": 14,
                "sound": {"enabled": true, "volume": 0.6},
                "flow": {"enabled": true}, "higgsfield": {"enabled": false},
            })
            .to_string(),
        )
        .unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_opendeck"));
        if !commands.is_empty() {
            for (name, script) in commands {
                let path = dir.path().join(name);
                std::fs::write(&path, script).unwrap();
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
            }
            cmd.env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()));
        }
        if home {
            cmd.env("HOME", dir.path());
        }
        let child = cmd
            .env("CLAUDE_CONFIG_DIR", dir.path().join("Claude profile"))
            // Profile GIFs go to the test folder, never the real Application Support.
            .env("OPENDECK_MEDIA_DIR", media_dir(&config))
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

/// Beside the test's config, inside its temporary folder.
fn media_dir(config: &std::path::Path) -> std::path::PathBuf {
    config.with_file_name("media")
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
    if response.status() != status {
        let code = response.status();
        panic!(
            "{method} {path}: {code} != {status}: {}",
            response.into_string().unwrap_or_default()
        );
    }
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

#[test]
fn clock_faces_are_validated_per_profile_and_previewed_without_hardware() {
    let port = available_port();
    let mut deck = Deck::with_home(port);
    deck.ready();
    let state = get(port, "/api/deck");
    let faces = &state["clock_styles"];
    assert_eq!(
        faces,
        &json!(["classic", "dial", "flip", "matrix", "calendar", "progress", "gif"])
    );
    let mut images = std::collections::HashSet::new();
    // A GIF has no gallery picture: each profile uploads its own.
    request(port, "GET", "/api/clocks/ko/gif.png", None, 404);
    for style in faces.as_array().unwrap().iter().filter(|s| *s != "gif") {
        let path = format!("/api/clocks/ko/{}.png", style.as_str().unwrap());
        let response = request(port, "GET", &path, None, 200);
        assert_eq!(response.header("Content-Type"), Some("image/png"));
        let mut png = Vec::new();
        response.into_reader().read_to_end(&mut png).unwrap();
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!((img.width(), img.height()), (458, 196));
        assert!(images.insert(png));
    }
    request(port, "GET", "/api/clocks/en/dial.png", None, 200);
    request(port, "GET", "/api/clocks/en/flip.apng", None, 404);
    request(port, "GET", "/api/clocks/ko/unknown.png", None, 404);
    let path = "/api/deck/assignments";
    let before = deck.disk();
    api(
        port,
        "PUT",
        path,
        json!({"clock_style":"bad","assignments":{"btn:13":"up"}}),
        422,
    );
    assert_eq!(before, deck.disk());
    let saved = api(port, "PUT", path, json!({"clock_style":"dial"}), 200);
    assert_eq!(
        saved["profiles"]["items"][0]["assignments"],
        state["profiles"]["items"][0]["assignments"]
    );
    let copy = api(port, "POST", "/api/profiles", json!({"source":"A"}), 201);
    assert_eq!(copy["profile"]["clock_style"], "dial");
    api(
        port,
        "PUT",
        path,
        json!({"profile_id":"B","clock_style":"flip"}),
        200,
    );
    api(
        port,
        "PUT",
        path,
        json!({"profile_id":"B","assignments":{"btn:13":"none"}}),
        200,
    );
    let profiles = &deck.disk()["profiles"];
    assert_eq!(profiles["active"], "A");
    assert_eq!(profiles["items"][0]["clock_style"], "dial");
    assert_eq!(profiles["items"][1]["clock_style"], "flip");
}

/// A GIF of solid frames, each shown for `ms`.
fn solid_gif(width: u32, height: u32, frames: u8, ms: u32) -> Vec<u8> {
    use image::{codecs::gif::GifEncoder, Delay, Frame, Rgba, RgbaImage};
    let mut bytes = Vec::new();
    GifEncoder::new(&mut bytes)
        .encode_frames((0..frames).map(|i| {
            let image =
                RgbaImage::from_pixel(width, height, Rgba([i.wrapping_mul(40), 90, 200, 255]));
            Frame::from_parts(image, 0, 0, Delay::from_numer_denom_ms(ms, 1))
        }))
        .unwrap();
    bytes
}

fn upload(port: u16, id: &str, body: &[u8], status: u16) -> Value {
    let path = format!("/api/media/wide-gif/{id}");
    let response = request(port, "POST", &path, Some(body), status);
    assert_eq!(response.header("Content-Type"), Some("application/json"));
    response.into_json().unwrap()
}

#[test]
fn wide_gif_is_checked_before_saving_and_follows_profile_copies_and_purges() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let media = media_dir(&deck.config);
    let file = |id: &str| media.join(id).join("wide.gif");

    // Refused files are not saved, and the answer says why.
    assert_eq!(upload(port, "A", b"hello", 415)["error"], "not_gif");
    let good = solid_gif(480, 480, 3, 70);
    assert_eq!(upload(port, "A", &good[..30], 422)["error"], "broken_gif");
    let mut big = good.clone();
    big.resize(10 * 1024 * 1024 + 1, 0);
    let refused = upload(port, "A", &big, 413);
    assert_eq!(refused["error"], "file_too_large");
    assert_eq!(refused["limits"]["file_bytes"], 10 * 1024 * 1024);
    let wide = upload(port, "A", &solid_gif(1025, 8, 1, 100), 422);
    assert_eq!(
        (&wide["error"], &wide["width"]),
        (&json!("gif_too_wide"), &json!(1025))
    );
    assert_eq!(
        upload(port, "A", &solid_gif(8, 8, 121, 100), 422)["error"],
        "too_many_frames"
    );
    assert_eq!(
        upload(port, "A", &solid_gif(8, 8, 21, 1000), 422)["error"],
        "gif_too_long"
    );
    assert!(!media.exists());
    let missing = request(port, "GET", "/api/media/wide-gif/A", None, 404);
    assert_eq!(missing.into_json::<Value>().unwrap()["error"], "missing");
    for bad in ["..", "A%2F..", "A/..", ""] {
        request(
            port,
            "POST",
            &format!("/api/media/wide-gif/{bad}"),
            Some(&good),
            404,
        );
    }

    let saved = upload(port, "A", &good, 200);
    assert_eq!(saved["frames"], 3);
    assert_eq!(
        (&saved["width"], &saved["height"]),
        (&json!(480), &json!(480))
    );
    assert_eq!(saved["loop_ms"], 210);
    assert_eq!(saved["speed"], "smooth");
    assert_eq!(saved["limits"]["recommended"], json!([458, 196]));
    assert!(saved["preview"]
        .as_str()
        .unwrap()
        .starts_with("data:image/png;base64,"));
    assert_eq!(std::fs::read(file("A")).unwrap(), good);
    assert_eq!(get(port, "/api/media/wide-gif/A")["frames"], 3);

    // Choosing the GIF records its file; the deck loads it in the background.
    let path = "/api/deck/assignments";
    api(port, "PUT", path, json!({"clock_style":"gif"}), 200);
    let profile = &deck.disk()["profiles"]["items"][0];
    assert_eq!(
        (&profile["clock_style"], &profile["wide_gif"]),
        (&json!("gif"), &json!("wide.gif"))
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    while get(port, "/api/deck")["wide_gif"]["state"] != "ok" {
        assert!(Instant::now() < deadline, "the GIF never loaded");
        thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(
        get(port, "/api/deck")["wide_gif"],
        json!({"profile":"A","file":"wide.gif","state":"ok"})
    );

    // A copy plays the same GIF from its own folder; the trash keeps it; a purge removes it.
    let copy = api(port, "POST", "/api/profiles", json!({"source":"A"}), 201);
    assert_eq!(copy["profile"]["id"], "B");
    assert_eq!(copy["profile"]["wide_gif"], "wide.gif");
    assert_eq!(std::fs::read(file("B")).unwrap(), good);
    api(port, "DELETE", "/api/profiles/B", Value::Null, 200);
    assert!(
        file("B").exists(),
        "a trashed profile can be restored with its GIF"
    );
    api(port, "DELETE", "/api/trash/B", Value::Null, 200);
    assert!(!media.join("B").exists());
    // A new profile under the freed id does not pick up a stale folder.
    std::fs::create_dir_all(media.join("B")).unwrap();
    std::fs::write(file("B"), &good).unwrap();
    api(port, "POST", "/api/profiles", json!({}), 201);
    assert!(!media.join("B").exists());

    // Another face drops the file name; the file stays for a later switch back.
    api(port, "PUT", path, json!({"clock_style":"dial"}), 200);
    let profile = &deck.disk()["profiles"]["items"][0];
    assert!(profile.get("wide_gif").is_none());
    assert!(file("A").exists());
    assert_eq!(get(port, "/api/deck")["wide_gif"], Value::Null);
}

#[test]
fn agy_uses_the_selected_cli_and_returns_only_usage_fields() {
    let port = available_port();
    let mut deck = Deck::with_commands(
        port,
        true,
        &[
            (
                "agy",
                r#"#!/bin/sh
case "$*" in
  --version) echo 1.5.32 ;;
  "usage --json")
    if [ -f "${0%/*}/login" ]; then
      echo 'Error: Please sign in to view account usage.' >&2
      exit 1
    fi
    echo '{"status":"SUCCESS","command":{"data":{"groups":[{"name":"private","buckets":[{"window":"5h","remaining_fraction":0.75},{"window":"weekly","remaining_fraction":0.5}]}]}}}'
    ;;
  *) exit 1 ;;
esac
"#,
            ),
            (
                "ssh",
                r#"#!/bin/sh
cat >/dev/null
echo "{\"checked\":$(date +%s),\"code\":3}"
"#,
            ),
        ],
    );
    deck.ready();
    assert_eq!(get(port, "/api/agy"), json!({"state":"off"}));
    let change = |enabled: bool, host: &str| {
        api(
            port,
            "PUT",
            "/api/settings",
            json!({"values":{"agy.enabled":enabled,"agy.host":host}}),
            200,
        )
    };
    change(true, "");
    let local = get(port, "/api/agy");
    assert!(local["checked"].as_i64().unwrap() > 0);
    assert_eq!(
        local,
        json!({"state":"live","checked":local["checked"],"five":25.0,"week":50.0})
    );
    change(true, "test-mac");
    assert_eq!(get(port, "/api/agy"), json!({"state":"login"}));
    std::fs::write(deck._dir.path().join("login"), "").unwrap();
    change(true, "");
    assert_eq!(get(port, "/api/agy"), json!({"state":"login"}));
    change(false, "");
    assert_eq!(get(port, "/api/agy"), json!({"state":"off"}));
    request(port, "POST", "/api/agy", None, 404);
}

#[test]
fn disabling_codex_stops_dashboard_usage_lookups() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    assert_eq!(get(port, "/api/settings")["values"]["codex.enabled"], true);
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"codex.enabled":false}}),
        200,
    );
    assert_eq!(get(port, "/api/codex"), json!({"state":"off"}));
    assert_eq!(deck.disk()["codex"]["enabled"], false);
    request(port, "POST", "/api/codex", None, 404);
}

#[test]
fn claude_connect_forwards_input_and_restores_only_the_status_line() {
    use std::{fs, io::Write, os::unix::fs::PermissionsExt};
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let url = "/api/claude";
    let dir = deck._dir.path().join("Claude profile");
    assert_eq!(get(port, url)["state"], "missing");
    assert!(!dir.exists());
    fs::create_dir(&dir).unwrap();
    let file = dir.join("settings.json");
    let backup = dir.join(".opendeck-statusline.json");
    let cache = dir.join(".opendeck-usage.json");
    let settings = || -> Value { serde_json::from_slice(&fs::read(&file).unwrap()).unwrap() };
    let connect = || api(port, "PUT", url, json!({"action":"connect"}), 200);
    let disconnect = || api(port, "PUT", url, json!({"action":"disconnect"}), 200);
    let run = |raw: &[u8]| {
        let mut proc = Command::new("/bin/sh")
            .args(["-c", settings()["statusLine"]["command"].as_str().unwrap()])
            .env("CLAUDE_CONFIG_DIR", &dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        proc.stdin.take().unwrap().write_all(raw).unwrap();
        let output = proc.wait_with_output().unwrap();
        assert!(output.status.success());
        output.stdout
    };
    let original = json!({"statusLine":{"type":"command","padding":2,
        "command":"printf 'custom '; /bin/cat # my status"},"theme":"dark"});
    fs::write(&file, original.to_string()).unwrap();
    assert_eq!(get(port, url), json!({"state":"off"}));
    assert_eq!(connect()["state"], "linked");
    let installed = settings();
    assert_eq!(installed["statusLine"]["padding"], 2);
    assert_eq!(connect()["state"], "linked");
    assert_eq!(installed, settings());
    let input = br#"{"session_id":"private","rate_limits":{"five_hour":{"used_percentage":20,"resets_at":4102444800},"seven_day":{"used_percentage":42}}}"#;
    assert_eq!(run(input), [b"custom ".as_slice(), input].concat());
    for path in [&cache, &backup, &file] {
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    assert!(!fs::read_to_string(&cache).unwrap().contains("private"));
    run(b"{}");
    let status = get(port, url);
    assert_eq!(status["five"], 20.0);
    assert_eq!(status["week"], 42.0);
    assert!(!status.to_string().contains("custom"));
    let mut edited = installed;
    edited["theme"] = json!("light");
    fs::write(&file, edited.to_string()).unwrap();
    assert_eq!(disconnect()["state"], "off");
    assert_eq!(settings()["statusLine"], original["statusLine"]);
    assert_eq!(settings()["theme"], "light");
    assert!(!backup.exists() && !cache.exists());

    fs::remove_file(&file).unwrap();
    assert_eq!(connect()["state"], "linked");
    run(br#"{"rate_limits":{"seven_day":{"used_percentage":0}}}"#);
    assert_eq!(get(port, url)["week"], 0.0);
    disconnect();
    assert_eq!(settings(), json!({}));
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
            "/assets/index.css",
            "text/css; charset=utf-8",
            &include_bytes!("../dashboard_dist/assets/index.css")[..],
        ),
        (
            "/assets/index.js",
            "application/javascript; charset=utf-8",
            &include_bytes!("../dashboard_dist/assets/index.js")[..],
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
        json!({"ok":true,"app":"opendeck"})
    );
    let settings = get(port, "/api/settings");
    let base: Value = serde_json::from_str(include_str!("../src/dashboard/schema.json")).unwrap();
    let fields = settings["schema"].as_array().unwrap();
    assert_eq!(fields.len(), base.as_array().unwrap().len());
    for (field, spec) in fields.iter().zip(base.as_array().unwrap()) {
        for (k, v) in spec.as_object().unwrap() {
            assert_eq!(&field[k], v);
        }
        assert!(field.get("default").is_some());
    }
    assert_eq!(settings["values"]["dashboard_web.port"], port);
    assert_eq!(settings["values"]["device_brightness"], 80);
    assert_eq!(settings["values"]["device_model"], "D200");
    let invalid_model = api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"device_model":null}}),
        422,
    );
    assert_eq!(
        invalid_model["errors"]["device_model"],
        "must be one of ['D200', 'D200X']"
    );
    assert!(settings["values"].get("feature_page_switching").is_none());
    let revision = settings["revision"].as_u64().unwrap();
    let before = deck.disk();
    let invalid = api(
        port,
        "POST",
        "/api/settings",
        json!({"values":{
            "profiles.active":"B", "ui_lang":"fr","device.vid":65536,"device.pid":1.5,
            "debug_input":1,"hooks.hosts":[42],"machines":[{}],"market.portfolio":[false],
            "screensaver_min":-1,"sound.volume":"1","studio.host":null,"removed.setting":true,
            "device_model":"D300","device_brightness":false,"feature_page_switching":true
        }}),
        422,
    );
    let keys = invalid["errors"].as_object().unwrap();
    assert_eq!(keys.len(), 15);
    assert_eq!(keys["feature_page_switching"], "unknown setting");
    assert_eq!(keys["profiles.active"], "unknown setting");
    assert_eq!(keys["screensaver_min"], "unknown setting");
    assert_eq!(keys["sound.volume"], "unknown setting");
    // 없앤 작업 현황·워크트리 설정은 더 이상 받지 않는다.
    assert_eq!(keys["hooks.hosts"], "unknown setting");
    assert_eq!(keys["studio.host"], "unknown setting");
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
            "d200x_wire.knob_base":19,"parcels.enabled":true
        }}),
        200,
    );
    assert_eq!(saved["revision"], revision + 1);
    assert_eq!(saved["values"]["device_model"], "D200X");
    assert_eq!(saved["values"]["parcels.enabled"], true);
    assert_eq!(saved["schema"], settings["schema"]);
    let disk = deck.disk();
    assert_eq!(disk["device_model"], "D200X");
    assert_eq!(disk["device_brightness"], 50);
    assert!(disk.get("feature_page_switching").is_none());
    assert_eq!(disk["d200x_wire"]["knob_base"], 19);
    assert_eq!(disk["parcels"]["enabled"], true);
    assert_eq!(disk["profiles"], before["profiles"]);
    assert_eq!(disk["input_actions"], before["input_actions"]);
    assert_eq!(disk["outside_dashboard"], 9);
    for key in [
        "agent_source",
        "hooks",
        "studio",
        "screensaver_min",
        "screensaver_scene",
        "aquarium_fish",
        "sound",
        "flow",
        "higgsfield",
    ] {
        assert!(!before[key].is_null(), "{key}");
        assert_eq!(disk[key], before[key], "{key}");
        assert!(saved["values"].get(key).is_none(), "{key}");
    }
    for key in [
        "agent_source",
        "hooks.hosts",
        "studio.enabled",
        "studio.host",
        "screensaver_min",
        "screensaver_scene",
        "aquarium_fish",
        "sound.enabled",
        "sound.volume",
        "flow.enabled",
        "higgsfield.enabled",
    ] {
        assert!(saved["values"].get(key).is_none(), "{key}");
        assert!(saved["schema"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["path"] != key));
    }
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
    assert_eq!(state.as_object().unwrap().len(), 11);
    assert_eq!(state["wide_gif"], Value::Null, "no profile shows a GIF");
    assert_eq!(state["layout_format"], 1);
    assert_eq!(state["layout_leftovers"], 0);
    assert_eq!(state["clock_styles"][0], "classic");
    assert_eq!(
        state["live"],
        json!({
            "active_profile":"A","page":0,"connected":false,"model":"D200","model_source":"default",
            "view":null,
            // Without a deck no probe has run yet.
            "machines":[{"name":"This Mac","state":"unknown","reason":null}]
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
        json!({"page":null,"page_name":null,"rev":0,"keys":[],"view":null})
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
        json!({"id":"B","name":"A copy","home_pages":state["profiles"]["items"][0]["home_pages"],"physical":state["profiles"]["items"][0]["physical"],"assignments":{"btn:0":"page:3"}})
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
            "assignments":{"btn:0":"profile_next"},"global_assignments":{"phys:0":"volume_up"}
        }),
        200,
    );
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({
            "profile_id":"B","assignments":{"btn:0":"profile_next"}
        }),
        200,
    );
    let switched = api(port, "POST", "/api/profiles/switch", json!({"id":"B"}), 200);
    assert_eq!(switched["live"]["active_profile"], "B");
    assert_eq!(deck.disk()["profiles"]["active"], "B");
    // Cycling profiles never targets a specific profile on either model.
    assert_eq!(
        get(port, "/api/profiles/B/delete-plan"),
        json!({"assigned":[],"in_layout":[],"trash_full":false,"oldest":null})
    );
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"device_model":"D200X"}}),
        200,
    );
    assert_eq!(
        get(port, "/api/profiles/B/delete-plan"),
        json!({
            "assigned":[],"in_layout":[],"trash_full":false,"oldest":null
        })
    );
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"device_model":"D200"}}),
        200,
    );
    let deleted = api(port, "DELETE", "/api/profiles/B", Value::Null, 200);
    assert_eq!(deleted["live"]["active_profile"], "A");
    assert_eq!(deleted["profiles"]["trash"][0]["id"], "B");
    assert_eq!(
        deleted["profiles"]["items"][0]["assignments"]["btn:0"],
        "profile_next"
    );
    let restored = api(port, "POST", "/api/profiles/B/restore", Value::Null, 200);
    assert_eq!(
        restored["profiles"]["items"][1]["assignments"]["btn:0"],
        "profile_next"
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
        json!({"assigned":[],"in_layout":[],"trash_full":true,"oldest":"B"})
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
    // Without a deck there is no location to show, in either response.
    assert_eq!(initial["live"]["view"], Value::Null);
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
        "PUT",
        "/api/deck/assignments",
        json!({"clock_style":"flip"}),
        200,
    );
    let mut event = String::new();
    for _ in 0..3 {
        stream.read_line(&mut event).unwrap();
    }
    assert_eq!(event, "event: assignments\ndata: {}\n\n");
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

#[test]
fn profile_folders_survive_restart_and_reject_invalid_edits_atomically() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let endpoint = "/api/deck/assignments";
    let blank = json!(vec![""; 10]);
    let mut child = json!({"name":"프론트엔드","pages":[blank]});
    child["pages"][0][2] = json!("machines");
    let mut parent = json!({"name":"개발","pages":[blank,blank]});
    parent["pages"][1][8] = child.clone();
    let mut pages = json!([blank, blank]);
    pages[1][4] = parent.clone();
    pages[0][3] = json!("summary");
    api(
        port,
        "PUT",
        endpoint,
        json!({"profile_id":"A","home_pages":pages}),
        200,
    );
    let a = get(port, "/api/profiles/A");
    assert_eq!(a["assignments"]["btn:0"], "page:3");
    assert_eq!(a["home_pages"], pages);
    let b = api(port, "POST", "/api/profiles", json!({"source":"A"}), 201);
    assert_eq!(b["profile"]["home_pages"], pages);
    let c = api(port, "POST", "/api/profiles", json!({}), 201);
    assert_eq!(c["profile"]["home_pages"], json!([blank]));
    assert_eq!(c["profile"]["assignments"], json!({}));

    let mut other = parent.clone();
    other["name"] = json!("other");
    for (folder, code) in [
        (parent.clone(), "duplicate_folder"),
        (child.clone(), "duplicate_folder"),
        (other.clone(), "duplicate_folder"),
    ] {
        let mut invalid = pages.clone();
        invalid[0][0] = folder;
        let response = api(
            port,
            "PUT",
            endpoint,
            json!({"profile_id":"A","assignments":{},"home_pages":invalid}),
            422,
        );
        assert_eq!(response["error"], code);
    }
    let mut deep = pages.clone();
    deep[1][4]["pages"][1][8]["pages"][0][1] = json!({"name":"third","pages":[blank]});
    assert_eq!(
        api(
            port,
            "PUT",
            endpoint,
            json!({"profile_id":"A","home_pages":deep}),
            422
        )["error"],
        "folder_depth"
    );
    assert_eq!(get(port, "/api/profiles/A"), a);
    for (field, value, code) in [
        ("color", "#123XYZ", "folder_color"),
        ("icon", "not-a-png", "folder_icon"),
    ] {
        let mut invalid = pages.clone();
        invalid[1][4][field] = json!(value);
        let reply = api(
            port,
            "PUT",
            endpoint,
            json!({"profile_id":"A","home_pages":invalid}),
            422,
        );
        assert_eq!(reply["error"], code);
        assert_eq!(get(port, "/api/profiles/A"), a);
    }
    let mut edited = pages.clone();
    edited[1][4]["pages"][1][8]["pages"][0][2] = json!("machines");
    edited[0][3] = json!("stocks");
    api(
        port,
        "PUT",
        endpoint,
        json!({"profile_id":"B","home_pages":edited,"assignments":{"btn:0":"page:4"}}),
        200,
    );
    api(
        port,
        "PUT",
        endpoint,
        json!({"profile_id":"C","home_pages":pages}),
        200,
    );
    api(port, "POST", "/api/profiles/switch", json!({"id":"B"}), 200);
    deck.child.kill().unwrap();
    deck.child.wait().unwrap();
    deck.child = Command::new(env!("CARGO_BIN_EXE_opendeck"))
        .env("OPENDECK_MEDIA_DIR", media_dir(&deck.config))
        .arg("--config")
        .arg(&deck.config)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    deck.ready();
    assert_eq!(get(port, "/api/deck")["profiles"]["active"], "B");
    assert_eq!(get(port, "/api/profiles/A"), a);
    let b = get(port, "/api/profiles/B");
    assert_eq!(b["home_pages"], edited);
    assert_eq!(b["assignments"]["btn:0"], "page:4");
    assert_eq!(get(port, "/api/profiles/C")["home_pages"], pages);
}

#[cfg(target_os = "macos")]
#[test]
fn app_picker_saves_icons_keeps_missing_keys_and_repicks_in_place() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let catalog = get(port, "/api/apps");
    let listed = catalog.as_array().unwrap();
    // Only the picker's two groups are listed; helpers and background apps are not.
    for app in listed {
        let path = app["path"].as_str().unwrap();
        let group = app["group"].as_str().unwrap();
        assert!(group == "mine" || group == "system", "{app}");
        assert!(!path.starts_with("/Library/"), "{path}");
    }
    let mut apps = listed
        .iter()
        .filter(|a| {
            a["group"] == "system"
                && a["path"]
                    .as_str()
                    .unwrap()
                    .starts_with("/System/Applications/")
        })
        .map(|a| &a["path"]);
    let pick = |path: &Value| api(port, "POST", "/api/apps/pick", json!({"path":path}), 200);
    let first = pick(apps.next().unwrap());
    let second = pick(apps.next().unwrap());
    for key in [&first, &second] {
        assert_eq!(key["fallback"], false);
        assert!(!key["icon"].as_str().unwrap().is_empty());
    }
    assert_ne!(first["icon"], second["icon"]);
    let blank = json!(vec![""; 10]);
    let mut pages = json!([blank]);
    pages[0][4] = json!({"name":"a","pages":[blank]});
    pages[0][4]["pages"][0][5] = json!({"name":"b","pages":[blank]});
    let nested = "/0/4/pages/0/5/pages/0/6";
    pages[0][7] = second.clone();
    *pages.pointer_mut(nested).unwrap() = first;
    let save = |pages: &Value| {
        api(
            port,
            "PUT",
            "/api/deck/assignments",
            json!({"profile_id":"A","home_pages":pages}),
            200,
        );
        assert_eq!(get(port, "/api/profiles/A")["home_pages"], *pages);
    };
    save(&pages);
    let missing = "/missing/Removed.app";
    pages.pointer_mut(nested).unwrap()["path"] = json!(missing);
    save(&pages);
    assert_eq!(
        api(
            port,
            "POST",
            "/api/apps/missing",
            json!({"paths":[missing,second["path"]]}),
            200
        ),
        json!([missing])
    );
    api(port, "POST", "/api/apps/pick", json!({"path":missing}), 404);
    assert_eq!(deck.disk()["profiles"]["items"][0]["home_pages"], pages);
    *pages.pointer_mut(nested).unwrap() = second;
    save(&pages);
}

#[test]
fn folder_trash_is_atomic_persistent_and_explicitly_emptied() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let endpoint = "/api/deck/assignments";
    let blank = json!(vec![""; 10]);
    let mut child = json!({"name":"child","pages":[blank]});
    child["pages"][0][0] = json!("up");
    // 없앤 작업 현황 칸이 남은 설정도 웹에서 그대로 저장할 수 있다.
    child["pages"][0][1] = json!("agents");
    let mut folder = json!({"name":"work","pages":[blank]});
    folder["pages"][0][0] = json!("up");
    folder["pages"][0][4] = child;
    let mut home = json!([blank, blank]);
    home[1][3] = folder.clone();
    let empty = json!([blank, blank]);
    let trash = json!([{"id":"removed","parentId":null,"page":1,"slot":3,"folder":folder}]);
    let save = |body| api(port, "PUT", endpoint, body, 200);
    save(json!({"profile_id":"A","home_pages":home}));
    let mut invalid = trash.clone();
    invalid[0]["slot"] = json!(10);
    api(
        port,
        "PUT",
        endpoint,
        json!({"profile_id":"A","home_pages":empty,"folder_trash":invalid}),
        422,
    );
    assert_eq!(get(port, "/api/profiles/A")["home_pages"], home);
    save(json!({"profile_id":"A","home_pages":empty,"folder_trash":trash}));
    save(json!({"profile_id":"A","home_pages":empty}));
    deck.child.kill().unwrap();
    deck.child.wait().unwrap();
    deck.child = Command::new(env!("CARGO_BIN_EXE_opendeck"))
        .env("OPENDECK_MEDIA_DIR", media_dir(&deck.config))
        .arg("--config")
        .arg(&deck.config)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    deck.ready();
    let profile = get(port, "/api/profiles/A");
    assert_eq!(profile["home_pages"], empty);
    assert_eq!(profile["folder_trash"], trash);
    save(json!({"profile_id":"A","home_pages":home,"folder_trash":[]}));
    assert_eq!(get(port, "/api/profiles/A")["home_pages"], home);
    save(json!({"profile_id":"A","home_pages":empty,"folder_trash":trash}));
    save(json!({"profile_id":"A","folder_trash":[]}));
    let disk = deck.disk();
    assert_eq!(disk["profiles"]["items"][0]["folder_trash"], json!([]));
    assert_eq!(disk["profiles"]["items"][0]["home_pages"], empty);
}

#[test]
fn quick_setup_media_saved_per_profile_and_duplicate_rejected_across_branches() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let blank = json!(vec![""; 10]);
    let mut pages = json!([blank, blank]);
    pages[0][2] = json!({"name":"개발","pages":[blank]});
    pages[1][4] = json!({"name":"미디어","pages":[[
        "media_previous","media_play_pause","media_next","","","","","","","up"
    ],blank]});
    let tools = json!({"name":"도구","pages":[blank]});
    pages[0][2]["pages"][0][1] = tools.clone();
    let other = api(port, "POST", "/api/profiles", json!({}), 201);
    let endpoint = "/api/deck/assignments";
    for id in [json!("A"), other["profile"]["id"].clone()] {
        api(
            port,
            "PUT",
            endpoint,
            json!({"profile_id":id,"home_pages":pages}),
            200,
        );
    }
    let mut invalid = pages.clone();
    invalid[1][4]["pages"][1][7] = tools;
    let result = api(
        port,
        "PUT",
        endpoint,
        json!({"profile_id":"A","home_pages":invalid}),
        422,
    );
    assert_eq!(result["error"], "duplicate_folder");
    assert_eq!(get(port, "/api/profiles/A")["home_pages"], pages);
}

#[test]
fn folder_move_and_explicit_copy_preserve_slots_and_reject_overflow() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let save = |pages: &Value, status| {
        api(
            port,
            "PUT",
            "/api/deck/assignments",
            json!({"profile_id":"A","home_pages":pages}),
            status,
        )
    };
    let blank = json!(vec![""; 10]);
    let mut home = json!([blank]);
    home[0][1] = json!("summary");
    home[0][2] = json!({"name":"개발","restoreId":"dev","pages":[blank]});
    home[0][2]["pages"][0][0] = json!({"name":"도구","restoreId":"tools","pages":[blank]});
    save(&home, 200);

    // The editor sends the source removal and destination insertion together.
    let key = std::mem::replace(&mut home[0][1], json!(""));
    home[0][2]["pages"][0][0]["pages"][0][4] = key;
    save(&home, 200);
    let moved = get(port, "/api/profiles/A");
    assert_eq!(moved["home_pages"][0][1], "");
    assert_eq!(
        moved["home_pages"][0][2]["pages"][0][0]["pages"][0][4],
        "summary"
    );

    home[0][1] = json!("summary");
    save(&home, 200);
    assert_eq!(get(port, "/api/profiles/A")["home_pages"], home);
    let persisted = deck.disk();
    let mut overflow = home.clone();
    overflow[0][1] = json!("");
    overflow[0][2]["pages"][0][0]["pages"][0] = json!(vec!["summary"; 11]);
    assert_eq!(save(&overflow, 422)["error"], "invalid_page");
    assert_eq!(get(port, "/api/profiles/A")["home_pages"], home);
    assert_eq!(deck.disk(), persisted);
}

// Characterization checks added before the dashboard refactor. They pin contracts that the
// other tests exercise but do not assert.
#[test]
fn refactor_contracts_body_limit_noop_switch_trash_query_and_failed_profile_write() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();

    // Bodies above 4 MiB are refused before parsing.
    let oversized = vec![b' '; 4 * 1024 * 1024 + 1];
    assert_eq!(
        request(port, "POST", "/api/profiles", Some(&oversized), 413)
            .into_json::<Value>()
            .unwrap(),
        json!({"error":"request too large"})
    );

    // Re-selecting the active profile changes neither the revision nor the file.
    let before = get(port, "/api/deck");
    let bytes = std::fs::read(&deck.config).unwrap();
    let again = api(port, "POST", "/api/profiles/switch", json!({"id":"A"}), 200);
    assert_eq!(again["revision"], before["revision"]);
    assert_eq!(std::fs::read(&deck.config).unwrap(), bytes);

    // Fill the trash: B..E active then deleted, then F created and deleted.
    for _ in 0..4 {
        api(port, "POST", "/api/profiles", Value::Null, 201);
    }
    for id in ["B", "C", "D", "E"] {
        api(
            port,
            "DELETE",
            &format!("/api/profiles/{id}"),
            Value::Null,
            200,
        );
    }
    api(port, "POST", "/api/profiles", Value::Null, 201);
    api(port, "DELETE", "/api/profiles/F", Value::Null, 200);
    let created = api(port, "POST", "/api/profiles", Value::Null, 201);
    let id = created["profile"]["id"].as_str().unwrap().to_string();
    assert_eq!(
        get(port, &format!("/api/profiles/{id}/delete-plan"))["trash_full"],
        true
    );
    // The last non-empty confirm_trash_full value decides.
    assert_eq!(
        api(
            port,
            "DELETE",
            &format!(
                "/api/profiles/{id}?confirm_trash_full=1&confirm_trash_full=0&confirm_trash_full="
            ),
            Value::Null,
            409
        )["error"],
        "trash_full"
    );
    api(
        port,
        "DELETE",
        &format!("/api/profiles/{id}?confirm_trash_full=&confirm_trash_full=1&confirm_trash_full="),
        Value::Null,
        200,
    );

    // A failed profile write answers 500 and leaves the running state intact.
    let state = get(port, "/api/deck");
    std::fs::remove_file(&deck.config).unwrap();
    std::fs::create_dir(&deck.config).unwrap();
    let error = api(
        port,
        "POST",
        "/api/profiles/A/rename",
        json!({"name":"Broken"}),
        500,
    );
    assert!(error["error"]
        .as_str()
        .unwrap()
        .starts_with("could not write config: "));
    assert_eq!(get(port, "/api/deck"), state);
}

// Every error body the profile and routing code can produce, compared whole. The UI
// translates these messages by pattern, and the refactor must not change their shape.
#[test]
fn refactor_contracts_error_bodies_and_edge_routes() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let blank = || json!(vec![""; 10]);
    let put = |body: Value, status: u16| api(port, "PUT", "/api/deck/assignments", body, status);

    // 404 bodies differ by endpoint.
    assert_eq!(
        api(port, "GET", "/api/profiles/ZZ", Value::Null, 404),
        json!({"error":"not_found"})
    );
    assert_eq!(
        api(
            port,
            "POST",
            "/api/profiles/ZZ/rename",
            json!({"name":"x"}),
            404
        ),
        json!({"error":"not_found","message":"no profile ZZ"})
    );
    assert_eq!(
        api(port, "POST", "/api/profiles/ZZ/restore", Value::Null, 404),
        json!({"error":"not_found","message":"no trashed profile ZZ"})
    );
    assert_eq!(
        api(
            port,
            "GET",
            "/api/profiles/ZZ/delete-plan",
            Value::Null,
            404
        ),
        json!({"error":"not_found","message":"no profile ZZ"})
    );
    for (method, path) in [
        ("GET", "/api/nope"),
        ("GET", "/api/profilesX"),
        ("GET", "/api/apps/pick"),
        ("GET", "/api/deck/nope"),
        ("POST", "/api/profiles/A/b/c"),
        ("DELETE", "/api/settings"),
    ] {
        assert_eq!(
            api(port, method, path, Value::Null, 404),
            json!({"error":"not found"}),
            "{method} {path}"
        );
    }
    // DELETE /api/settings never reads its body; other API writes reject a bad one first.
    assert_eq!(
        request(port, "DELETE", "/api/settings", Some(b"not json"), 404)
            .into_json::<Value>()
            .unwrap(),
        json!({"error":"not found"})
    );
    for path in ["/api/deck/nope", "/api/apps/pick", "/api/trash/x"] {
        assert_eq!(
            request(port, "POST", path, Some(b"not json"), 400)
                .into_json::<Value>()
                .unwrap(),
            json!({"error":"expected a JSON object"}),
            "{path}"
        );
    }
    assert_eq!(
        request(port, "PUT", "/api/settings", Some(b"[]"), 400)
            .into_json::<Value>()
            .unwrap(),
        json!({"error":"expected {\"values\": {...}}"})
    );

    // 422 with a single message.
    assert_eq!(
        api(
            port,
            "POST",
            "/api/profiles/A/rename",
            json!({"name":"  "}),
            422
        ),
        json!({"error":"empty_name","message":"profile name is empty"})
    );
    let mut bad_key = blank();
    bad_key[0] = json!("bogus");
    let mut bad_app = blank();
    bad_app[0] = json!({"type":"app","path":"/nowhere","name":"X","icon":""});
    let mut bad_name = blank();
    bad_name[0] = json!({"name":" Work ","pages":[blank()]});
    for (pages, code, message) in [
        (json!([]), "invalid_pages", "At least one page is required"),
        (json!([[""]]), "invalid_page", "Expected ten shortcut slots"),
        (json!([bad_key]), "invalid_key", "Unknown shortcut"),
        (
            json!([bad_app]),
            "invalid_app",
            "Invalid application shortcut",
        ),
        (
            json!([bad_name]),
            "folder_name",
            "Enter a trimmed folder name",
        ),
    ] {
        assert_eq!(
            put(json!({"home_pages": pages}), 422),
            json!({"error":code,"message":message})
        );
    }
    let mut trapped = blank();
    trapped[0] = json!({"name":"Work","pages":[blank()]});
    assert_eq!(
        put(
            json!({"home_pages":[trapped],"assignments":{"btn:10":"none","btn:11":"none","btn:12":"none","btn:13":"none"}}),
            422
        ),
        json!({"error":"folder_no_exit","message":"Work page 1 cannot reach Up or Home. Assign an exit before saving."})
    );
    assert_eq!(
        put(json!({"folder_trash":"nope"}), 422),
        json!({"error":"invalid_trash","message":"Invalid folder trash"})
    );

    // 422 with per-field errors.
    assert_eq!(
        put(json!({"assignments":[]}), 422),
        json!({"error":"invalid","errors":{"_":"assignments must be objects"}})
    );
    assert_eq!(
        put(
            json!({"assignments":{
                "btn:0":{"type":"app","path":"/nowhere"},
                "btn:1":"",
                "btn:2":"bogus",
                "btn:3":"profile:ZZ",
                "phys:0":"home",
                "btn:99":"home"
            }}),
            422
        ),
        json!({"error":"invalid","errors":{
            "btn:0":"Invalid application shortcut",
            "btn:1":"action must be a non-empty string",
            "btn:2":"unknown action: bogus",
            "btn:3":"unknown action: profile:ZZ",
            "phys:0":"not a display button slot",
            "btn:99":"not a display button slot"
        }})
    );

    // 409 limits, with their messages.
    for _ in 0..4 {
        api(port, "POST", "/api/profiles", Value::Null, 201);
    }
    assert_eq!(
        api(port, "POST", "/api/profiles", Value::Null, 409),
        json!({"error":"limit","message":"at most 5 active profiles"})
    );
    api(port, "DELETE", "/api/profiles/B", Value::Null, 200);
    api(port, "POST", "/api/profiles", Value::Null, 201);
    assert_eq!(
        api(port, "POST", "/api/profiles/B/restore", Value::Null, 409),
        json!({"error":"limit","message":"at most 5 active profiles; delete one first"})
    );
}

#[test]
fn codex_status_uses_only_the_session_log_under_home() {
    let port = available_port();
    let mut deck = Deck::with_home(port);
    deck.ready();
    assert_eq!(get(port, "/api/settings")["values"]["codex.enabled"], true);
    assert_eq!(get(port, "/api/codex"), json!({"state":"missing"}));
    // `~/.codex`가 없으면 캐시하지 않으므로 로그를 두면 바로 읽는다. auth.json이 없어 네트워크는 쓰지 않는다.
    let sessions = deck._dir.path().join(".codex/sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let at = chrono::Utc::now();
    std::fs::write(
        sessions.join("session.jsonl"),
        json!({"timestamp":at,"payload":{"type":"token_count","rate_limits":{
            "limit_id":"codex",
            "primary":{"window_minutes":300,"used_percent":25,"resets_at":at.timestamp()+600},
            "secondary":{"window_minutes":10080,"used_percent":40,"resets_at":at.timestamp()+86400}
        }}})
        .to_string(),
    )
    .unwrap();
    let status = get(port, "/api/codex");
    assert_eq!(
        status,
        json!({"state":"log","checked":at.timestamp(),"five":25.0,"week":40.0})
    );
    // 덱과 함께 쓰는 25초 캐시 안에서는 같은 결과를 준다.
    std::fs::remove_dir_all(&sessions).unwrap();
    assert_eq!(get(port, "/api/codex"), status);
    request(port, "POST", "/api/codex", None, 404);
    request(port, "PUT", "/api/codex", None, 404);
}

#[test]
fn stale_save_bases_are_refused_without_touching_the_config() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    api(port, "POST", "/api/profiles", Value::Null, 201);
    let token = |state: &Value, id: &str| state["profiles"]["base_tokens"][id].clone();
    let first = get(port, "/api/deck");
    let a = token(&first, "A");
    assert!(a.is_string());
    // The token is a response value only: it is not stored anywhere.
    assert!(!deck.disk().to_string().contains(a.as_str().unwrap()));
    assert!(first["profiles"]["items"][0].get("base_token").is_none());

    // Switching the active profile or changing the brightness leaves A's base alone.
    api(port, "POST", "/api/profiles/switch", json!({"id":"B"}), 200);
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"device_brightness":100}}),
        200,
    );
    assert_eq!(token(&get(port, "/api/deck"), "A"), a);

    // A save from this base succeeds and gives a new base.
    let saved = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":a,"assignments":{"btn:2":"volume_up"}}),
        200,
    );
    let a2 = token(&saved, "A");
    assert_ne!(a2, a);
    assert!(!deck.disk().to_string().contains(a2.as_str().unwrap()));
    // Renaming does not move the base: a layout save never writes the name.
    api(
        port,
        "POST",
        "/api/profiles/A/rename",
        json!({"name":"Renamed"}),
        200,
    );
    assert_eq!(token(&get(port, "/api/deck"), "A"), a2);
    // Another window still holding the old base cannot overwrite it.
    let before = deck.disk();
    let stale = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":a,"assignments":{"btn:3":"volume_down"}}),
        409,
    );
    assert_eq!(stale["error"], "profile_changed");
    assert_eq!(deck.disk(), before);
    // B is unaffected by A's edits.
    let b = token(&saved, "B");
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"B","base_token":b,"assignments":{"btn:2":"volume_up"}}),
        200,
    );

    // An edit of the file itself changes the base too.
    let mut edited = deck.disk();
    edited["profiles"]["items"][0]["name"] = json!("Edited");
    edited["profiles"]["items"][0]["assignments"]["btn:5"] = json!("volume_up");
    std::thread::sleep(Duration::from_millis(1100));
    std::fs::write(&deck.config, edited.to_string()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while get(port, "/api/deck")["profiles"]["items"][0]["name"] != "Edited" {
        assert!(Instant::now() < deadline, "the file edit was not picked up");
        thread::sleep(Duration::from_millis(50));
    }
    let refused = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":a2,"assignments":{}}),
        409,
    );
    assert_eq!(refused["error"], "profile_changed");

    // Trashed and deleted profiles are told apart from changed ones.
    let current = token(&get(port, "/api/deck"), "A");
    api(port, "DELETE", "/api/profiles/A", Value::Null, 200);
    let trashed = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":current,"assignments":{}}),
        409,
    );
    assert_eq!(trashed["error"], "profile_trashed");
    api(port, "DELETE", "/api/trash/A", Value::Null, 200);
    let deleted = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":current,"assignments":{}}),
        409,
    );
    assert_eq!(deleted["error"], "profile_deleted");
    // A profile created again under the freed id is not the one the old base was read from.
    let b_old = token(&get(port, "/api/deck"), "B");
    api(port, "POST", "/api/profiles", Value::Null, 201);
    api(port, "POST", "/api/profiles/switch", json!({"id":"A"}), 200);
    api(port, "DELETE", "/api/profiles/B", Value::Null, 200);
    api(port, "DELETE", "/api/trash/B", Value::Null, 200);
    let recreated = api(port, "POST", "/api/profiles", Value::Null, 201);
    assert_eq!(recreated["profile"]["id"], "B");
    let replaced = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"B","base_token":b_old,"assignments":{}}),
        409,
    );
    assert_eq!(replaced["error"], "profile_replaced");
    // Without a token the old behaviour stays (no concurrent-edit protection).
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"B","assignments":{"btn:4":"volume_up"}}),
        200,
    );
}

#[test]
fn layout_migration_keeps_legacy_files_until_applied_then_backs_up_and_applies_once() {
    use std::os::unix::fs::PermissionsExt;
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let token = |state: &Value, id: &str| state["profiles"]["base_tokens"][id].clone();
    let legacy = |disk: &Value| {
        disk.get("layout_format").is_none()
            && disk["profiles"]["items"][0]["assignments"]
                .get("btn:0")
                .is_some()
    };
    // A format-1 file stays format 1 through startup, settings, profile commands and saves.
    assert!(legacy(&deck.disk()), "startup");
    assert_eq!(get(port, "/api/deck")["layout_format"], 1);
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"device_brightness":100}}),
        200,
    );
    api(port, "POST", "/api/profiles", Value::Null, 201);
    api(port, "POST", "/api/profiles/switch", json!({"id":"B"}), 200);
    api(
        port,
        "POST",
        "/api/profiles/A/rename",
        json!({"name":"Work"}),
        200,
    );
    let a = token(&get(port, "/api/deck"), "A");
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":a,"assignments":{"btn:0":"page:4","btn:2":"volume_up"}}),
        200,
    );
    // Clone, delete, restore and an outside edit followed by a save.
    let copy = api(port, "POST", "/api/profiles", json!({"source":"A"}), 201);
    let copy = copy["profile"]["id"].as_str().unwrap().to_owned();
    api(
        port,
        "DELETE",
        &format!("/api/profiles/{copy}"),
        Value::Null,
        200,
    );
    api(
        port,
        "POST",
        &format!("/api/profiles/{copy}/restore"),
        Value::Null,
        200,
    );
    let mut outside = deck.disk();
    outside["outside_dashboard"] = json!(10);
    let revision = get(port, "/api/deck")["revision"].as_u64().unwrap();
    thread::sleep(Duration::from_millis(20));
    std::fs::write(&deck.config, format!("{outside:#}\n")).unwrap();
    // Wait until the runtime has read the outside edit.
    let start = Instant::now();
    while get(port, "/api/deck")["revision"].as_u64().unwrap() == revision {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the outside edit was not read"
        );
        thread::sleep(Duration::from_millis(50));
    }
    let a = token(&get(port, "/api/deck"), "A");
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":a,"assignments":{"btn:0":"page:4","btn:2":"volume_up"}}),
        200,
    );
    assert_eq!(
        deck.disk()["outside_dashboard"],
        10,
        "the outside edit was read"
    );
    assert!(
        legacy(&deck.disk()),
        "after settings, profile commands and a save"
    );
    // Delete and restore add no empty fields to a profile.
    assert!(deck.disk()["profiles"]["items"][0]
        .get("folder_trash")
        .is_none());
    let backups = deck.config.with_file_name("config.json.backups");

    // The preview: key 1 holds page:4 over Summary, key 3 volume_up over an empty slot.
    let plan = get(port, "/api/deck/migration");
    assert_eq!(
        (plan["format"].clone(), plan["target"].clone()),
        (json!(1), json!(2))
    );
    let entries = plan["entries"].as_array().unwrap();
    let both = entries.iter().find(|e| e["key"] == "items:A:0").unwrap();
    assert_eq!(
        (
            both["case"].clone(),
            both["assigned"].clone(),
            both["item"].clone()
        ),
        (json!("both"), json!("page:4"), json!("summary"))
    );
    assert!(both["free"]
        .as_array()
        .unwrap()
        .contains(&json!({"page":0,"slot":1})));
    assert_eq!(
        entries.iter().find(|e| e["key"] == "items:A:2").unwrap()["case"],
        "move"
    );
    let basis = plan["basis"].clone();

    // Refusals write nothing and make no backup.
    let before = std::fs::read(&deck.config).unwrap();
    let refused = |body: Value, status: u16, code: &str| {
        assert_eq!(
            api(port, "POST", "/api/deck/migration", body, status)["error"],
            code
        );
        assert_eq!(std::fs::read(&deck.config).unwrap(), before);
        assert!(!backups.exists());
    };
    refused(json!({"basis":basis}), 422, "migration_unresolved");
    refused(
        json!({"basis":"stale","resolutions":{}}),
        409,
        "migration_changed",
    );
    refused(
        json!({"basis":basis,"resolutions":{"items:A:0":{"keep":"assigned","to":{"page":0,"slot":3}}}}),
        422,
        "migration_destination",
    );
    refused(
        json!({"basis":basis,"resolutions":{"items:A:0":{"keep":"assigned","to":{"page":1,"slot":0}}}}),
        422,
        "migration_destination",
    );

    // Apply: page:4 takes key 1, Summary moves to key 2, volume_up fills key 3.
    let done = api(
        port,
        "POST",
        "/api/deck/migration",
        json!({"basis":basis,"resolutions":{
            "items:A:0":{"keep":"assigned","to":{"page":0,"slot":1}},
            format!("items:{copy}:0"):{"keep":"item","to":{"page":0,"slot":1}},
        }}),
        200,
    );
    let backup = PathBuf::from(done["backup"].as_str().unwrap());
    assert_eq!(backup.parent().unwrap(), backups);
    assert_eq!(
        std::fs::read(&backup).unwrap(),
        before,
        "the bytes as they were"
    );
    assert_eq!(
        std::fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        std::fs::metadata(&backups).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let disk = deck.disk();
    assert_eq!(disk["layout_format"], 2);
    let work = &disk["profiles"]["items"][0];
    assert_eq!(work["home_pages"][0][0], "page:4");
    assert_eq!(work["home_pages"][0][1], "summary");
    assert_eq!(work["home_pages"][0][2], "volume_up");
    assert!(work["assignments"]
        .as_object()
        .unwrap()
        .keys()
        .all(|k| !matches!(k.as_str(), "btn:0" | "btn:2")));
    assert_eq!(disk["outside_dashboard"], 10, "other settings untouched");
    assert_eq!(done["layout_format"], 2);

    // Once only: no second backup, nothing to plan.
    assert_eq!(
        api(
            port,
            "POST",
            "/api/deck/migration",
            json!({"basis":basis}),
            409
        )["error"],
        "already_migrated"
    );
    assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 1);
    assert_eq!(get(port, "/api/deck/migration")["entries"], json!([]));

    // A restart reads the migrated file as it is: nothing is written, keys 1–10 stay gone.
    let migrated = std::fs::read(&deck.config).unwrap();
    deck.child.kill().unwrap();
    deck.child.wait().unwrap();
    deck.child = Command::new(env!("CARGO_BIN_EXE_opendeck"))
        .env("OPENDECK_MEDIA_DIR", media_dir(&deck.config))
        .arg("--config")
        .arg(&deck.config)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    deck.ready();
    assert_eq!(std::fs::read(&deck.config).unwrap(), migrated);
    assert_eq!(get(port, "/api/deck")["layout_format"], 2);
    assert!(get(port, "/api/profiles/A")["assignments"]
        .get("btn:0")
        .is_none());

    // New-format saves: a base and profile are required, an old page's base is refused,
    // keys 1–10 belong to the layout, which now takes actions.
    let saved = std::fs::read(&deck.config).unwrap();
    assert_eq!(
        api(
            port,
            "PUT",
            "/api/deck/assignments",
            json!({"profile_id":"A","assignments":{}}),
            409
        )["error"],
        "refresh_required"
    );
    assert_eq!(
        api(
            port,
            "PUT",
            "/api/deck/assignments",
            json!({"profile_id":"A","base_token":a,"assignments":{}}),
            409
        )["error"],
        "format_changed"
    );
    let now = token(&get(port, "/api/deck"), "A");
    let bad = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":now,"assignments":{"btn:4":"home"}}),
        422,
    );
    assert!(bad["errors"]["btn:4"].is_string());
    // A page action must name a screen of the deck.
    let mut wrong = work["home_pages"].clone();
    wrong[0][7] = json!("page:99");
    let bad = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":now,"home_pages":wrong}),
        422,
    );
    assert!(bad["message"].as_str().unwrap().contains("page:99"));
    assert_eq!(std::fs::read(&deck.config).unwrap(), saved);
    let mut pages = work["home_pages"].clone();
    pages[0][4] = json!("profile:B");
    pages[0][6] = json!("media_mute");
    let mut old = vec![json!(""); 10];
    old[0] = json!("profile:B");
    let trash = json!([{"id":"t1","parentId":null,"page":0,"slot":8,
        "folder":{"name":"Old","pages":[old]}}]);
    for invalid in [json!({"home_pages":pages}), json!({"folder_trash":trash})] {
        let mut body = invalid;
        body["profile_id"] = json!("A");
        body["base_token"] = json!(now);
        assert_eq!(
            api(port, "PUT", "/api/deck/assignments", body, 422)["error"],
            "invalid_key"
        );
    }
    assert_eq!(std::fs::read(&deck.config).unwrap(), saved);
    pages[0][4] = json!("profile_next");
    let mut trash = trash;
    trash[0]["folder"]["pages"][0][0] = json!("profile_next");
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":now,"home_pages":pages,"folder_trash":trash}),
        200,
    );
    // Cycling still works after deleting a profile, including in trashed folders.
    assert_eq!(
        get(port, "/api/profiles/B/delete-plan")["in_layout"],
        json!([])
    );
    api(port, "POST", "/api/profiles/switch", json!({"id":"A"}), 200);
    api(port, "DELETE", "/api/profiles/B", Value::Null, 200);
    let a = &deck.disk()["profiles"]["items"][0];
    assert_eq!(a["home_pages"][0][4], "profile_next");
    assert_eq!(
        a["folder_trash"][0]["folder"]["pages"][0][0],
        "profile_next"
    );
    // The next save is accepted: nothing points at the deleted profile.
    let now = token(&get(port, "/api/deck"), "A");
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":now,"home_pages":a["home_pages"],"folder_trash":a["folder_trash"]}),
        200,
    );
}

#[test]
fn retired_profile_targets_cannot_be_saved_for_existing_profiles() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    api(port, "POST", "/api/profiles", Value::Null, 201);
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"device_model":"D200X"}}),
        200,
    );
    let before = deck.disk();
    let err = api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({
            "profile_id":"A",
            "assignments":{"btn:10":"profile:B"},
            "global_assignments":{"phys:0":"profile:B","knob:1:press":"profile:B"}
        }),
        422,
    );
    for slot in ["btn:10", "phys:0", "knob:1:press"] {
        assert_eq!(err["errors"][slot], "unknown action: profile:B");
    }
    assert_eq!(deck.disk(), before);
}

/// Resolve every choice of a migration plan the simplest way and apply it.
fn migrate_all(port: u16) -> Value {
    let plan = get(port, "/api/deck/migration");
    let mut res = serde_json::Map::new();
    for e in plan["entries"].as_array().unwrap() {
        let key = e["key"].as_str().unwrap().to_owned();
        match e["case"].as_str().unwrap() {
            "both" => {
                res.insert(key, json!({"keep":"assigned","to":e["free"][0]}));
            }
            "none_over" => {
                res.insert(key, json!({"keep":"show"}));
            }
            _ => {}
        }
    }
    api(
        port,
        "POST",
        "/api/deck/migration",
        json!({"basis":plan["basis"],"resolutions":res}),
        200,
    )
}

#[test]
fn keys_an_older_version_writes_back_never_block_a_save_and_are_offered_to_move_again() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    // The fixture's key 1 names no screen; fix it as a user would, then move.
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"assignments":{"btn:0":"page:4"}}),
        200,
    );
    migrate_all(port);
    assert_eq!(deck.disk()["layout_format"], 2);
    // An older OpenDeck saves key 1 back into profile A's keys.
    let mut outside = deck.disk();
    let slot0 = outside["profiles"]["items"][0]["home_pages"][0][0].clone();
    outside["profiles"]["items"][0]["assignments"]["btn:0"] = json!("volume_up");
    let revision = get(port, "/api/deck")["revision"].as_u64().unwrap();
    thread::sleep(Duration::from_millis(20));
    std::fs::write(&deck.config, format!("{outside:#}\n")).unwrap();
    let start = Instant::now();
    while get(port, "/api/deck")["revision"].as_u64().unwrap() == revision {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "the outside edit was not read"
        );
        thread::sleep(Duration::from_millis(50));
    }
    // No editor sees it; only the count is told.
    let state = get(port, "/api/deck");
    assert_eq!(state["layout_leftovers"], 1);
    let shown = state["profiles"]["items"][0]["assignments"].clone();
    assert!(shown.get("btn:0").is_none(), "{shown}");
    // A save as the dashboard sends it (the whole map it was shown) passes and keeps key 1.
    let mut keys = shown.clone();
    keys["btn:10"] = json!("volume_down");
    let base = state["profiles"]["base_tokens"]["A"].clone();
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":base,"assignments":keys}),
        200,
    );
    let disk = deck.disk();
    assert_eq!(
        disk["profiles"]["items"][0]["assignments"]["btn:0"],
        "volume_up"
    );
    assert_eq!(
        disk["profiles"]["items"][0]["assignments"]["btn:10"],
        "volume_down"
    );
    // Sending it unchanged passes too; changing it is still refused.
    let state = get(port, "/api/deck");
    let base = state["profiles"]["base_tokens"]["A"].clone();
    let mut same = keys.clone();
    same["btn:0"] = json!("volume_up");
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":base,"assignments":same}),
        200,
    );
    let base = get(port, "/api/deck")["profiles"]["base_tokens"]["A"].clone();
    let mut changed = keys.clone();
    changed["btn:0"] = json!("volume_down");
    api(
        port,
        "PUT",
        "/api/deck/assignments",
        json!({"profile_id":"A","base_token":base,"assignments":changed}),
        422,
    );
    // The move is offered for that key alone, with the same preview, backup and checks.
    let plan = get(port, "/api/deck/migration");
    assert_eq!(plan["entries"].as_array().unwrap().len(), 1, "{plan}");
    assert_eq!(plan["entries"][0]["key"], "items:A:0");
    let done = migrate_all(port);
    assert!(std::path::Path::new(done["backup"].as_str().unwrap()).exists());
    assert_eq!(done["layout_leftovers"], 0);
    let disk = deck.disk();
    let a = &disk["profiles"]["items"][0];
    assert!(a["assignments"].get("btn:0").is_none());
    assert_eq!(a["assignments"]["btn:10"], "volume_down");
    let placed: Vec<&Value> = a["home_pages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p.as_array().unwrap())
        .collect();
    assert!(placed.contains(&&json!("volume_up")));
    assert!(placed.contains(&&slot0) || slot0 == "" || slot0 == "volume_up");
    let again = api(
        port,
        "POST",
        "/api/deck/migration",
        json!({"basis":get(port, "/api/deck/migration")["basis"],"resolutions":{}}),
        409,
    );
    assert_eq!(again["error"], "already_migrated");
}

#[test]
fn icon_burst_alongside_settings_and_layout_does_not_block_later_requests() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let barrier = std::sync::Barrier::new(16);
    std::thread::scope(|scope| {
        let start = &barrier;
        for i in 0..14 {
            scope.spawn(move || {
                start.wait();
                let path = format!("/api/deck/screen/icon/{i}.png");
                // The subprocess has no USB device, so there is no completed icon.
                let reply = api(port, "GET", &path, Value::Null, 404);
                assert_eq!(reply["error"], "not_found");
            });
        }
        for path in ["/api/settings", "/api/deck"] {
            scope.spawn(move || {
                start.wait();
                assert!(get(port, path).is_object());
            });
        }
    });
    assert_eq!(
        get(port, "/api/deck")["slots"].as_array().unwrap().len(),
        14
    );
}

#[test]
fn market_settings_use_shared_defaults_and_apply_complete_patches_atomically() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let before = deck.disk();
    let settings = get(port, "/api/settings");
    let values = &settings["values"];
    let schema = settings["schema"].as_array().unwrap();
    let spec = |path: &str| schema.iter().find(|s| s["path"] == path).unwrap();
    assert_eq!(
        values["market.views"],
        json!(["top", "kosdaq", "movers", "portfolio", "sectors", "macro"])
    );
    assert_eq!(values["market.views"], spec("market.views")["options"]);
    assert_eq!(values["market.sectors"].as_array().unwrap().len(), 10);
    assert_eq!(values["market.movers_count"], 5);
    assert_eq!(
        values["market.macro"].as_array().unwrap(),
        &spec("market.macro")["options"].as_array().unwrap()[..10]
    );
    let indicators = spec("market.macro")["indicators"].as_array().unwrap();
    assert_eq!(indicators.len(), 13);
    for (i, item) in indicators.iter().enumerate() {
        assert_eq!(item["id"], spec("market.macro")["options"][i]);
    }
    assert_eq!(
        get(port, "/api/market/sectors"),
        json!({"state":"disabled","names":[],"complete":false,"updated_at":null})
    );
    request(port, "POST", "/api/market/sectors", None, 404);
    assert_eq!(deck.disk(), before);
    for (path, bad) in [
        ("market.views", json!([])),
        ("market.views", json!(["macro", "macro"])),
        ("market.views", json!(["missing"])),
        ("market.macro", json!(["unknown"])),
        ("market.macro", json!([])),
        ("market.macro", spec("market.macro")["options"].clone()),
        ("market.movers_count", json!(0)),
        ("market.movers_count", json!(6)),
        ("market.movers_count", json!(2.5)),
        ("market.portfolio", json!(["00000A"])),
        ("market.portfolio", json!(["000001", "000001"])),
        ("market.sectors", json!([" "])),
        ("market.sectors", json!(vec!["foo"; 11])),
    ] {
        let problem = api(
            port,
            "PUT",
            "/api/settings",
            json!({"values":{(path):bad,"market.enabled":true}}),
            422,
        );
        assert!(problem["errors"][path].is_string());
        assert_eq!(deck.disk(), before);
    }
    let patch = json!({"market.views":["portfolio","sectors","macro"],"market.sectors":["호텔,레스토랑,레저","은행"],
                     "market.portfolio":["005930"],"market.macro":["gold","wti"],"market.movers_count":3});
    let saved = api(port, "PUT", "/api/settings", json!({"values":patch}), 200);
    for (key, value) in patch.as_object().unwrap() {
        assert_eq!(&saved["values"][key], value);
    }
    assert_eq!(deck.disk()["market"]["sectors"][0], "호텔,레스토랑,레저");
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"market.sectors":[]}}),
        200,
    );
    assert_eq!(
        get(port, "/api/settings")["values"]["market.sectors"],
        json!([])
    );
    let mut legacy = deck.disk();
    legacy["market"]["portfolio"] = json!(vec!["old"; 11]);
    std::fs::write(&deck.config, legacy.to_string()).unwrap();
    api(
        port,
        "PUT",
        "/api/settings",
        json!({"values":{"market.movers_count":2}}),
        200,
    );
    assert_eq!(
        deck.disk()["market"]["portfolio"],
        legacy["market"]["portfolio"]
    );
}

#[test]
fn control_permission_check_is_read_only_and_actions_are_explicit() {
    let port = available_port();
    let mut deck = Deck::start(port, true);
    deck.ready();
    let before = deck.disk();
    let path = "/api/control-permission";
    let status = get(port, path);
    assert!(status["granted"].is_boolean());
    assert_eq!(status["packaged"], false);
    assert!(matches!(
        status["pane"].as_str(),
        Some("accessibility" | "override" | "deviceControl" | "privacy")
    ));
    for invalid in [
        json!({}),
        json!({"action":"allow"}),
        json!({"action":"settings","url":"other"}),
    ] {
        api(port, "PUT", path, invalid, 400);
    }
    request(port, "POST", path, None, 404);
    assert_eq!(deck.disk(), before);
}

#[test]
fn long_press_assignments_are_validated_copied_and_cleared_without_changing_taps() {
    let port = available_port();
    let mut deck = Deck::with_home(port);
    deck.ready();
    let path = "/api/deck/assignments";
    let before = deck.disk();
    let mut row = json!(vec![""; 10]);
    row[1] = json!({"type":"press","tap":"machines","long_press":"volume_up"});
    row[2] = json!({"name":"Folder","long_press":"media_mute","pages":[row]});
    for bad in [
        json!({"long_press":{"phys:0":"up"}}),
        json!({"long_press":{"knob:1:press":"up"}}),
        json!({"long_press":{"btn:4":"up"}}),
        json!({"long_press":{"btn:13":{"type":"app","path":"/Applications/Example.app"}}}),
        json!({"long_press":{"btn:10":"profile:B"}}),
        json!({"long_press":{"btn:10":"page:3"}}),
        json!({"long_press":{"btn:10":"page"}}),
        json!({"long_press":{"btn:10":"none"}}),
    ] {
        api(port, "PUT", path, bad, 422);
        assert_eq!(before, deck.disk());
    }
    let mut bad = row.clone();
    bad[2]["pages"][0][1]["long_press"] = json!("unknown");
    api(port, "PUT", path, json!({"home_pages":[bad]}), 422);
    assert_eq!(before, deck.disk());
    let holds = json!({"btn:11":"refresh","btn:13":"page:4"});
    let saved = api(
        port,
        "PUT",
        path,
        json!({"home_pages":[row],"long_press":holds}),
        200,
    );
    let p = &saved["profiles"]["items"][0];
    assert_eq!(p["long_press"], holds);
    assert_eq!(p["home_pages"][0], row);
    let copy = api(port, "POST", "/api/profiles", json!({"source":"A"}), 201);
    assert_eq!(copy["profile"]["long_press"], holds);
    assert_eq!(copy["profile"]["home_pages"][0], row);
    api(
        port,
        "PUT",
        path,
        json!({"profile_id":"A","long_press":{}}),
        200,
    );
    let disk = deck.disk();
    let profiles = &disk["profiles"]["items"];
    assert!(profiles[0].get("long_press").is_none());
    assert_eq!(profiles[0]["home_pages"][0], row);
    assert_eq!(profiles[1]["long_press"], holds);
}
