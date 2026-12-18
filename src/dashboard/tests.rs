use super::*;
use crate::app::Intent;
use crate::deck::{Event, Renderer};
use crate::presentation;
use std::sync::{Arc, Mutex};
use tiny_http::Method;

struct Rig {
    app: App,
    dashboard: Dashboard,
    connected: bool,
}

fn get(url: &str) -> ureq::Response {
    ureq::get(url).call().unwrap()
}

fn request(base: &str, method: &str, path: &str, body: Value, status: u16) -> Value {
    let request = ureq::request(method, &format!("{base}{path}"));
    let response = match if body.is_null() {
        request.call()
    } else {
        request.send_json(body)
    } {
        Ok(response) | Err(ureq::Error::Status(_, response)) => response,
        Err(err) => panic!("{method} {path}: {err}"),
    };
    assert_eq!(response.status(), status, "{method} {path}");
    assert_eq!(response.header("Cache-Control"), Some("no-store"));
    assert_eq!(response.header("Content-Type"), Some("application/json"));
    response.into_json().unwrap()
}

#[test]
fn http_assignments_drive_input_and_current_icons() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(
        json!({"device_model":"D200X", "input_actions": {"btn:0": "page:3"}, "ui_lang": "en"}),
    );
    let dashboard = Dashboard::new(
        dir.path().join("config.json"),
        dir.path().join("media"),
        &mut app.cfg,
    );
    let live = dashboard.live.clone();
    dashboard.publish(&mut app, true);
    let rig = Arc::new(Mutex::new(Rig {
        app,
        dashboard,
        connected: true,
    }));
    let server_rig = rig.clone();
    let server = web::Web::start(0, live, move |req| {
        let mut rig = server_rig.lock().unwrap();
        let Rig {
            app,
            dashboard,
            connected,
        } = &mut *rig;
        dashboard.api(req, app, *connected).0
    })
    .unwrap();
    let base = format!("http://{}", server.addr());
    let state = request(&base, "GET", "/api/deck", Value::Null, 200);
    assert_eq!(
        state["model"],
        json!({"model":"D200X","source":"manual","extra_inputs":true})
    );
    assert_eq!(state["slots"].as_array().unwrap().len(), 25);
    let actions = state["actions"].as_array().unwrap();
    assert_eq!(actions.len(), 18);
    assert!(!actions.iter().any(|a| a["id"] == "profile"));
    assert!(actions
        .iter()
        .any(|a| a["id"] == "media_mute" && a["directional"] == false));
    for id in ["page_prev", "page_next", "up", "home", "profile_next"] {
        assert!(actions
            .iter()
            .any(|a| a["id"] == id && a["directional"] == false));
    }
    assert_eq!(
        state["actions"][1],
        json!({"id":"page","label":"Go to page","directional":false,"prefix":true})
    );
    assert_eq!(state["global_assignments"], json!({}));
    let initial = request(&base, "GET", "/api/profiles/A", Value::Null, 200);
    assert_eq!(initial["assignments"]["btn:0"], "page:3");

    {
        let mut rig = rig.lock().unwrap();
        let previous = rig.app.cfg.clone();
        rig.app.cfg["ui_lang"] = json!("ko");
        rig.app.cfg["device_brightness"] = json!(20);
        rig.app.apply_config(&previous);
        assert!(!rig.app.en());
        assert_eq!(crate::controls::LEVELS[rig.app.bright_idx()], 20);
        let previous = rig.app.cfg.clone();
        rig.app.cfg["ui_lang"] = json!("en");
        rig.app.apply_config(&previous);
    }

    let draw = Renderer::new().unwrap();
    let render = || {
        let mut rig = rig.lock().unwrap();
        let (sent, wide) = presentation::render(&rig.app, 0);
        let icons = draw.icons(&sent, &wide).unwrap();
        let page = rig.app.nav().page;
        let view = rig.app.view().cloned();
        rig.dashboard
            .screen
            .publish(page, view.as_ref(), true, &sent, &wide, icons);
    };
    let icon = |i: u8| {
        use std::io::Read;
        let screen = request(&base, "GET", "/api/deck/screen", Value::Null, 200);
        let rev = &screen["keys"][i as usize]["rev"];
        let response = get(&format!("{base}/api/deck/screen/icon/{i}.png?rev={rev}"));
        assert_eq!(response.header("Content-Type"), Some("image/png"));
        let mut bytes = Vec::new();
        response.into_reader().read_to_end(&mut bytes).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        bytes
    };
    render();
    let before = icon(0);
    let _wide = icon(13);
    let invalid = request(
        &base,
        "PUT",
        "/api/deck/assignments",
        json!({
            "assignments": {"phys:0":"none","btn:9":"profile:Z","btn:10":null,"btn:11":"missing"},
            "global_assignments": {"btn:0":"none","knob:0:left":"page_next","knob:1:right":"profile_next"}
        }),
        422,
    );
    assert_eq!(
        invalid["errors"],
        json!({
            "phys:0":"not a display button slot","btn:9":"unknown action: profile:Z","btn:10":"action must be a non-empty string",
            "btn:11":"unknown action: missing","btn:0":"not a physical button / knob slot",
            "knob:0:left":"page_next is not a directional action (knob rotation accepts only directional actions)",
            "knob:1:right":"profile_next is not a directional action (knob rotation accepts only directional actions)"
        })
    );
    assert_eq!(
        request(&base, "GET", "/api/profiles/A", Value::Null, 200),
        initial
    );
    let saved = request(
        &base,
        "PUT",
        "/api/deck/assignments",
        json!({
            "assignments":{"btn:0":"page:4"}, "global_assignments":{"knob:0:left":"volume_down"}
        }),
        200,
    );
    assert_eq!(
        saved["profiles"]["items"][0]["assignments"],
        json!({"btn:0":"page:4"})
    );
    assert_eq!(saved["global_assignments"]["knob:0:left"], "volume_down");
    // A request for the previous screen's picture does not get the new one.
    let stale = ureq::get(&format!("{base}/api/deck/screen/icon/0.png?rev=1")).call();
    assert!(stale.is_ok(), "unchanged rev still serves");
    render();
    let stale = ureq::get(&format!("{base}/api/deck/screen/icon/0.png?rev=1")).call();
    assert!(matches!(stale, Err(ureq::Error::Status(409, _))));
    assert_ne!(icon(0), before);
    let screen = request(&base, "GET", "/api/deck/screen", Value::Null, 200);
    assert_eq!(screen["page_name"], "Home");
    assert_eq!(screen["page"], 0);
    assert_eq!(screen["rev"], 2);
    assert_eq!(screen["keys"].as_array().unwrap().len(), 14);
    // The names are those of the drawn keys: key 1 is covered by its assignment.
    assert_eq!(screen["keys"][0]["title"], "Go to page 4");
    let wide_before = screen["keys"][10].clone();
    assert_eq!(screen["keys"][0]["image"], false);
    assert_eq!(screen["keys"][0]["icon"], true);
    assert_eq!(screen["keys"][0]["rev"], 2);
    assert_eq!(screen["keys"][13]["rev"], 1);
    // A shared key (11) covered by an action: its text follows its picture, not the ◀ below.
    request(
        &base,
        "PUT",
        "/api/deck/assignments",
        json!({"assignments":{"btn:0":"page:4","btn:10":"volume_up","btn:13":"home"}}),
        200,
    );
    render();
    let screen = request(&base, "GET", "/api/deck/screen", Value::Null, 200);
    let covered = &screen["keys"][10];
    assert_ne!(
        covered["title"], wide_before["title"],
        "{covered} vs {wide_before}"
    );
    let (sent, wide) = presentation::render(&rig.lock().unwrap().app, 0);
    let drawn = crate::presentation::keys::drawn_keys(&sent, &wide);
    for i in 0..14 {
        for part in ["header", "title", "sub"] {
            assert_eq!(screen["keys"][i][part], drawn[i][part], "key {i} {part}");
        }
    }
    // The wide key's picture is the wide frame: its name is the text drawn there.
    let first = wide
        .0
        .iter()
        .map(|l| l.0.trim())
        .find(|t| !t.is_empty())
        .unwrap();
    assert_eq!(screen["keys"][13]["title"], first);
    {
        let app = &mut rig.lock().unwrap().app;
        assert!(matches!(
            app.handle(
                Event {
                    index: 17,
                    encoder: true,
                    action: 2
                },
                true
            )
            .as_slice(),
            [Intent::System(crate::controls::Job::Volume(-1))]
        ));
        app.handle(
            Event {
                index: 0,
                encoder: false,
                action: 1,
            },
            true,
        );
        assert_eq!(app.nav().page, Page::Machines);
    }
    let disk = crate::config::load_config(&dir.path().join("config.json")).unwrap();
    assert_eq!(
        disk["profiles"]["items"][0]["assignments"],
        json!({"btn:0":"page:4","btn:10":"volume_up","btn:13":"home"})
    );
    assert_eq!(
        disk["profiles"]["items"][0]["physical"]["knob:0:left"],
        "volume_down"
    );
}

#[test]
fn starter_defaults_apply_once_without_replacing_personal_layouts() {
    let home = json!([["summary", "machines", "stocks", "", "", "", "", "", "", ""]]);
    let old = json!([["summary", "", "", "machines", "", "stocks", "", "", "", ""]]);
    for pages in [None, Some(old.clone()), Some(home.clone())] {
        let mut cfg = pages.map_or_else(|| json!({}), |pages| json!({
            "layout_format":2,"profiles":{"items":[{"id":"A","name":"A","home_pages":pages}]}
        }));
        domain::profile::normalize(&mut cfg, &RULES);
        assert_eq!(cfg["profiles"]["active"], "A");
        let profile = &mut cfg["profiles"]["items"][0];
        assert_eq!(profile["name"], "기본프로필");
        assert_eq!(profile["home_pages"], home);
        profile["name"] = json!("A");
        profile["home_pages"] = old.clone();
        let before = cfg.clone();
        domain::profile::normalize(&mut cfg, &RULES);
        assert_eq!(cfg, before);
    }
    let custom = json!([["summary",{"name":"Dev","pages":[vec!["";10]]},"","machines","","stocks","","","",""]]);
    for (name, pages) in [("Work", old), ("A", custom)] {
        let mut cfg = json!({"layout_format":2,"profiles":{"items":[{"id":"A","name":name,"home_pages":pages}]}});
        domain::profile::normalize(&mut cfg, &RULES);
        assert_eq!(cfg["profiles"]["items"][0]["home_pages"], pages);
        if name == "Work" {
            assert_eq!(cfg["profiles"]["items"][0]["name"], name);
        }
    }
}

#[test]
fn starter_has_only_home_shortcuts_and_builtin_navigation_on_both_models() {
    let mut cfg = json!({});
    for model in ["D200", "D200X", "D200X", "D200"] {
        cfg["device_model"] = json!(model);
        domain::profile::normalize(&mut cfg, &RULES);
        let extra = model == "D200X";
        let state = domain::profile::describe(&cfg, extra, &RULES);
        let starter = &state["profiles"]["items"][0];
        assert_eq!(
            starter["home_pages"],
            json!([["summary", "machines", "stocks", "", "", "", "", "", "", ""]])
        );
        assert_eq!(starter["assignments"], json!({}));
        assert_eq!(starter["physical"], json!({}));
        assert_eq!(cfg["input_actions"], json!({}));
        assert_eq!(state["global_assignments"], json!({}));
        for slot in domain::layout::slots(true) {
            assert_eq!(crate::controls::assignment(&cfg, &slot), None, "{slot}");
        }
        assert_eq!(
            &domain::navigation::shared_navigation(starter, extra)[..4],
            &["page_prev", "home", "page_next", "up"]
        );
    }
}

#[test]
fn only_a_new_config_starts_in_the_new_layout_format() {
    let mut fresh = json!({"ui_lang": "ko", "device_brightness": 50});
    domain::profile::normalize(&mut fresh, &RULES);
    assert_eq!(fresh["layout_format"], 2);
    assert!(fresh["profiles"]["items"][0]["assignments"]
        .as_object()
        .is_none_or(|m| m.keys().all(|k| !matches!(k.as_str(), "btn:0" | "btn:9"))));
    // Normalizing again changes nothing: no second write at the next start.
    let again = fresh.clone();
    domain::profile::normalize(&mut fresh, &RULES);
    assert_eq!(fresh, again);
    for legacy in [
        json!({"input_actions": {"btn:0": "home"}}),
        json!({"home_layout": ["summary"]}),
        json!({"inputs": {}}),
        json!({"profiles": {"active": "A", "items": [{"id": "A", "home_pages": [vec![""; 10]]}]}}),
    ] {
        let mut cfg = legacy.clone();
        domain::profile::normalize(&mut cfg, &RULES);
        assert!(cfg.get("layout_format").is_none(), "{legacy}");
    }
}

#[test]
fn folder_migration_preserves_one_active_home_and_independent_inputs() {
    let mut cfg = json!({
        "device_model":"D200X",
        "home_layout":["", "stocks", "limits"],
        "input_actions":{"phys:0":"media_next","knob:1:press":"page_prev"},
        "profiles":{"active":"B","items":[
            {"id":"A","assignments":{"btn:4":"volume_down"}},
            {"id":"B","assignments":{"btn:5":"volume_up"}}
        ],"trash":[{"id":"C","assignments":{"btn:6":"page:1"}}]}
    });
    domain::profile::normalize(&mut cfg, &RULES);
    let items = &cfg["profiles"]["items"];
    assert_eq!(items[0]["home_pages"], json!([vec![""; 10]]));
    assert_eq!(
        items[1]["home_pages"][0],
        json!(["", "stocks", "limits", "", "", "", "", "", "", ""])
    );
    assert_eq!(items[0]["assignments"]["btn:4"], "volume_down");
    assert_eq!(items[1]["assignments"]["btn:5"], "volume_up");
    assert_eq!(
        cfg["profiles"]["trash"][0]["assignments"]["btn:6"],
        "page:1"
    );
    let dir = tempfile::tempdir().unwrap();
    let mut dashboard = Dashboard::new(
        dir.path().join("config.json"),
        dir.path().join("media"),
        &mut cfg,
    );
    let mut app = App::new(cfg);
    let req = ApiRequest {
        method: tiny_http::Method::Put,
        path: "/api/deck/assignments".into(),
        body: json!({"profile_id":"A","global_assignments":{"phys:0":"volume_down","knob:1:press":"page_next"}}),
        confirm_trash_full: false,
        rev: None,
    };
    dashboard.api(req, &mut app, true);
    assert_eq!(
        crate::controls::assignment(&app.cfg, "phys:0"),
        Some("media_next")
    );
    assert_eq!(
        crate::controls::assignment(&app.cfg, "knob:1:press"),
        Some("page_prev")
    );
    app.cfg["profiles"]["active"] = json!("A");
    let expected = app.cfg.clone();
    domain::profile::normalize(&mut app.cfg, &RULES);
    assert_eq!(app.cfg, expected);
    assert_eq!(
        crate::controls::assignment(&app.cfg, "phys:0"),
        Some("volume_down")
    );
    assert_eq!(
        crate::controls::assignment(&app.cfg, "knob:1:press"),
        Some("page_next")
    );
}

#[test]
fn migration_preserves_every_legacy_input_and_home_slot_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut cfg = json!({
        "home_layout":["limits","","machines","","agents","","summary","","","stocks"],
        "inputs":{}, "input_actions":{}
    });
    let slots = domain::layout::slots(true);
    for (i, key) in slots.iter().enumerate() {
        let section = if i % 2 == 0 {
            "inputs"
        } else {
            "input_actions"
        };
        cfg[section][key] = json!(if i % 2 == 0 {
            "volume_up"
        } else {
            "volume_down"
        });
    }
    cfg["input_actions"]["btn:0"] = json!("page:3");
    cfg["input_actions"]["phys:0"] = json!("none");
    let legacy = cfg.clone();
    std::fs::write(&path, legacy.to_string()).unwrap();
    Dashboard::new(path.clone(), path.with_file_name("media"), &mut cfg);
    let mut disk = crate::config::load_config(&path).unwrap();
    assert_eq!(disk, cfg);
    assert_eq!(disk["inputs"], legacy["inputs"]);
    for key in slots {
        let expected = legacy["input_actions"]
            .get(&key)
            .unwrap_or(&legacy["inputs"][&key]);
        assert_eq!(
            crate::controls::assignment(&disk, &key),
            expected.as_str(),
            "{key}"
        );
        if legacy["input_actions"].get(&key).is_some() {
            assert_eq!(disk["input_actions"][&key], *expected);
        }
    }
    assert_eq!(
        crate::controls::profile(&disk)["home_pages"],
        json!([legacy["home_layout"]])
    );
    Dashboard::new(path.clone(), path.with_file_name("media"), &mut disk);
    assert_eq!(disk, cfg);
}

#[test]
fn migration_does_not_reseed_empty_profiles_after_switch_or_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut cfg = json!({
        "profiles":{"active":"missing","items":[
            {"id":"B","assignments":{"btn:1":"media_next"}},
            {"id":"A","assignments":{"btn:2":"volume_up"}}
        ],"trash":[{"id":"C","assignments":{"btn:3":"volume_down"}}]},
        "input_actions":{"btn:1":"page:3","phys:1":"volume_down"}
    });
    let legacy = cfg.clone();
    let mut dashboard = Dashboard::new(path.clone(), path.with_file_name("media"), &mut cfg);
    assert_eq!(cfg["profiles"]["active"], "B");
    assert_eq!(
        crate::controls::assignment(&cfg, "btn:1"),
        Some("media_next")
    );
    cfg["profiles"]["active"] = json!("A");
    dashboard.save(&cfg).unwrap();
    let mut disk = crate::config::load_config(&path).unwrap();
    Dashboard::new(path.clone(), path.with_file_name("media"), &mut disk);
    assert_eq!(crate::controls::assignment(&disk, "btn:1"), None);
    assert_eq!(disk["input_actions"]["btn:1"], "page:3");
    for bucket in ["items", "trash"] {
        for (i, profile) in disk["profiles"][bucket]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            assert_eq!(
                profile["assignments"],
                legacy["profiles"][bucket][i]["assignments"]
            );
            assert_eq!(profile["physical"]["phys:1"], "volume_down");
            let expected = if profile["id"] == "B" {
                // Format 1 overlays keep their original positions.
                json!([["summary", "", "", "machines", "", "stocks", "", "", "", ""]])
            } else {
                json!([vec![""; 10]])
            };
            assert_eq!(profile["home_pages"], expected);
        }
    }
}

#[test]
fn migration_clone_is_independent_and_plain_creation_stays_empty() {
    use tiny_http::Method::{Post, Put};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let mut cfg = json!({"device_model":"D200X","input_actions":{"btn:4":"page:3","phys:0":"volume_up","knob:1:press":"page_prev"}});
    let mut dashboard = Dashboard::new(path.clone(), path.with_file_name("media"), &mut cfg);
    let mut app = App::new(cfg);
    let mut send = |method, endpoint: &str, body, status| {
        let req = ApiRequest {
            method,
            path: endpoint.into(),
            body,
            confirm_trash_full: false,
            rev: None,
        };
        let reply = dashboard.api(req, &mut app, true).0;
        assert_eq!(
            reply.status,
            status,
            "{}",
            String::from_utf8_lossy(&reply.body)
        );
        crate::config::load_config(&path).unwrap()["profiles"]["items"].clone()
    };
    let blank = json!(vec![""; 10]);
    let mut pages = json!([blank, blank]);
    pages[0][9] = json!("limits");
    pages[1][2] = json!({"id":"work","name":"Work","pages":[blank,blank]});
    pages[1][2]["pages"][1][4] = json!({"id":"tools","name":"Tools","pages":[blank]});
    let child = &mut pages[1][2]["pages"][1][4]["pages"][0];
    child[0] = json!("up");
    child[1] = json!("machines");
    child[2] = json!({"type":"app","path":"/Applications/Test.app","name":"Test","icon":"","fallback":true});
    let endpoint = "/api/deck/assignments";
    let original = send(Put, endpoint, json!({"home_pages":pages}), 200)[0].clone();
    send(Post, "/api/profiles", json!({}), 201);
    send(Post, "/api/profiles/switch", json!({"id":"B"}), 200);
    let items = send(Post, "/api/profiles", json!({"source":"A"}), 201);
    assert_eq!(items[1]["home_pages"], json!([blank]));
    assert_eq!(items[1]["assignments"], json!({}));
    assert_eq!(items[1]["physical"], json!({}));
    for field in ["home_pages", "assignments", "physical"] {
        assert_eq!(items[2][field], original[field]);
    }
    pages[1][2]["pages"][1][4]["pages"][0][2] = json!("summary");
    let edited = send(
        Put,
        endpoint,
        json!({"profile_id":"C","home_pages":pages,
        "assignments":{"btn:4":"page:1"},"global_assignments":{"phys:0":"volume_down","knob:1:press":"page_next"}}),
        200,
    );
    assert_eq!(edited[0], original);
    assert_eq!(edited[2]["home_pages"], pages);
    assert_eq!(edited[2]["physical"]["phys:0"], "volume_down");
    assert_eq!(edited[2]["physical"]["knob:1:press"], "page_next");
    assert_eq!(edited[2]["assignments"]["btn:4"], "page:1");
    send(
        Put,
        endpoint,
        json!({"profile_id":"A","home_pages":[blank],"assignments":{}}),
        200,
    );
    let mut disk = crate::config::load_config(&path).unwrap();
    Dashboard::new(path.clone(), path.with_file_name("media"), &mut disk);
    assert_eq!(disk["profiles"]["items"][2], edited[2]);
    assert_eq!(disk["profiles"]["items"][1], items[1]);
    assert_eq!(crate::controls::assignment(&disk, "btn:4"), None);
    assert_eq!(crate::controls::assignment(&disk, "phys:0"), None);
}

#[test]
#[ignore = "requires exclusive Ulanzi USB access, macOS app icons and Node"]
fn attached_folder_round_trip() {
    use crate::runtime::{connect, Connection};
    use std::time::{Duration, Instant};

    fn press(app: &mut App, index: u8) {
        for action in [1, 0] {
            // The wide key returns to the launching folder on a long press.
            if index == 13 && action == 0 {
                std::thread::sleep(Duration::from_millis(810));
            }
            app.handle(
                Event {
                    index,
                    action,
                    encoder: false,
                },
                false,
            );
        }
    }

    fn show(app: &App, deck: &mut Connection, expected: (usize, usize, u8)) -> deck::Icons {
        assert_eq!(
            (
                app.nav().folder_path.len(),
                app.nav().layout_page,
                app.nav().page.id()
            ),
            expected
        );
        let now = crate::util::now();
        let (tiles, wide) = presentation::render(app, now);
        deck.output
            .update(app, chrono::DateTime::from_timestamp(now, 0).unwrap());
        let start = Instant::now();
        loop {
            if let Some(sent) = deck.output.poll(Instant::now()).unwrap() {
                assert_eq!(sent.frame.page, app.nav().page);
                static RENDERER: std::sync::LazyLock<Renderer> =
                    std::sync::LazyLock::new(|| Renderer::new().unwrap());
                let expected_icons = RENDERER.icons(&tiles, &wide).unwrap();
                assert!(
                    sent.icons == expected_icons,
                    "unexpected frame for {expected:?}"
                );
                eprintln!(
                    "USB {:?} {:?} {:?}",
                    expected,
                    app.nav().folder_path,
                    tiles[&0].title
                );
                return sent.icons;
            }
            assert!(
                start.elapsed() < Duration::from_secs(30),
                "missing USB frame {expected:?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn check_folder(icons: &deck::Icons, slot: u8) {
        let img = image::load_from_memory(&icons[&slot]).unwrap().into_rgb8();
        assert_eq!(img.dimensions(), (196, 196));
        for (y, h) in [(50, 70), (134, 30)] {
            assert!(image::imageops::crop_imm(&img, 32, y, 132, h)
                .to_image()
                .pixels()
                .any(|p| p != img.get_pixel(0, 0)));
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    let blank = json!(vec![""; 10]);
    let mut app = App::new(json!({"ui_lang":"ko","profiles":{"active":"A","items":[
        {"id":"A","home_pages":[blank,blank]}, {"id":"B","home_pages":[["limits","","","","","","","","",""],blank]}
    ]}}));
    let mut dashboard = Dashboard::new(path.clone(), path.with_file_name("media"), &mut app.cfg);
    let mut device = connect(&mut app).unwrap();
    let mut save = |app: &mut App, deck: Option<&mut Connection>, body: Value| {
        let previous = app.cfg.clone();
        let (method, route) = if body.get("id").is_some() {
            (Method::Post, "/api/profiles/switch")
        } else {
            (Method::Put, "/api/deck/assignments")
        };
        let (reply, _) = dashboard.api(
            ApiRequest {
                method,
                path: route.into(),
                body,
                confirm_trash_full: false,
                rev: None,
            },
            app,
            deck.is_some(),
        );
        assert_eq!(
            reply.status,
            200,
            "{}",
            String::from_utf8_lossy(&reply.body)
        );
        assert!(previous != app.cfg);
        assert_eq!(crate::config::load_config(&path).unwrap(), app.cfg);
    };

    let setup = std::process::Command::new("node")
        .args([
            "--input-type=module",
            "-e",
            r#"
        import {addSetup,blankPage} from './dashboard_ui/src/domain/quickSetup.js';
        console.log(JSON.stringify(addSetup([blankPage(),blankPage()],{},'개발')));
    "#,
        ])
        .output()
        .unwrap();
    assert!(setup.status.success());
    let mut pages: Value = serde_json::from_slice(&setup.stdout).unwrap();
    pages[0][0]["restoreId"] = json!("dev");
    save(&mut app, Some(&mut device), json!({"home_pages":pages}));
    check_folder(&show(&app, &mut device, (0, 0, 0)), 0);
    assert_eq!(app.shortcuts()[0]["name"], "개발");
    press(&mut app, 0);
    show(&app, &mut device, (1, 0, 0));

    let key = crate::apps::pick("/System/Applications/Calculator.app").unwrap();
    assert_eq!(key["fallback"], false);
    pages[0][0]["pages"][0][3] = json!({"name":"프론트엔드","restoreId":"front","icon":key["icon"],"pages":[
        [key,"summary","","","","","","home","page_next","up"],
        ["limits","","","","","","","home","page_prev","up"]
    ]});
    save(&mut app, Some(&mut device), json!({"home_pages":pages}));
    check_folder(&show(&app, &mut device, (1, 0, 0)), 3);
    assert_eq!(app.shortcuts()[3]["name"], "프론트엔드");
    for (button, expected) in [
        (3, (2, 0, 0)),
        (8, (2, 1, 0)),
        (8, (2, 0, 0)),
        (1, (2, 0, 1)),
        (13, (2, 0, 0)),
        (9, (1, 0, 0)),
        (1, (1, 0, 4)),
        (0, (1, 0, 17)),
        (10, (1, 0, 4)),
        (13, (1, 0, 0)),
        (3, (2, 0, 0)),
        (8, (2, 1, 0)),
        (7, (0, 0, 0)),
        (0, (1, 0, 0)),
        (3, (2, 0, 0)),
        (8, (2, 1, 0)),
    ] {
        press(&mut app, button);
        show(&app, &mut device, expected);
    }
    save(&mut app, Some(&mut device), json!({"id":"B"}));
    show(&app, &mut device, (0, 0, 0));
    assert_eq!(app.shortcuts()[0], "limits");
    press(&mut app, 12);
    show(&app, &mut device, (0, 1, 0));
    app = App::new(crate::config::load_config(&path).unwrap());
    assert_eq!(app.cfg["profiles"]["active"], "B");
    show(&app, &mut device, (0, 0, 0));
    save(&mut app, Some(&mut device), json!({"id":"A"}));
    show(&app, &mut device, (0, 0, 0));
    press(&mut app, 0);
    press(&mut app, 3);
    press(&mut app, 8);
    show(&app, &mut device, (2, 1, 0));
    let mut moved = pages[0][0]["pages"][0][3].take();
    pages[0][0]["pages"][0][3] = json!("summary");
    moved["pages"][1][0] = json!("machines");
    pages[1][2] =
        json!({"name":"Tools","restoreId":"tools","pages":[[moved,"","","","","","","","","up"]]});
    save(&mut app, Some(&mut device), json!({"home_pages":pages}));
    assert_eq!(app.nav().folder_path, [(1, 2), (0, 0)]);
    assert_eq!(app.shortcuts()[0], "machines");
    show(&app, &mut device, (2, 1, 0));
    let original = pages.clone();
    pages[1][2]["pages"][0][0] = json!("");
    save(
        &mut app,
        Some(&mut device),
        json!({"home_pages":pages,"folder_trash":[{"id":"1","parentId":"tools","page":0,"slot":0,"folder":moved}]}),
    );
    assert_eq!(app.nav().folder_path, [(1, 2)]);
    show(&app, &mut device, (1, 0, 0));
    save(
        &mut app,
        Some(&mut device),
        json!({"home_pages":original,"folder_trash":[]}),
    );
    press(&mut app, 0);
    show(&app, &mut device, (2, 0, 0));
    pages[1][2] = json!("");
    save(
        &mut app,
        Some(&mut device),
        json!({"home_pages":pages,"folder_trash":[{"id":"2","parentId":null,"page":1,"slot":2,"folder":original[1][2]}]}),
    );
    show(&app, &mut device, (0, 0, 0));
    press(&mut app, 0);
    show(&app, &mut device, (1, 0, 0));
    drop(device);
    for id in ["machines", "agents", "summary"] {
        pages[0][1] = json!(id);
        save(&mut app, None, json!({"home_pages":pages}));
    }
    let mut reopened = connect(&mut app).unwrap();
    assert_eq!(app.shortcuts()[1], "summary");
    check_folder(&show(&app, &mut reopened, (0, 0, 0)), 0);
}

// Moved from profiles.rs: rule violations go through the same reply mapper as HTTP.
mod navigation_tests {
    use super::*;
    use domain::profile::{execute, Command};
    fn assignments(cfg: &mut Value, body: &Value, extra: bool) -> Result<(), Reply> {
        execute(cfg, Command::SaveAssignments(body), extra, &RULES)
            .map(|_| ())
            .map_err(|err| adapters::http::reply::error_reply(err, false))
    }

    #[test]
    fn retired_shortcuts_are_removed_from_saved_profiles_and_trash_only_once() {
        let mut page = json!(vec![""; 10]);
        page[0] = json!("profile:B");
        page[1] = json!("profile_next");
        page[2] = json!({"type":"app","name":"profile:B","path":"/Applications/Work.app"});
        let folder = json!({"name":"profile:B","pages":[[{"name":"nested","pages":[page]}]]});
        let profile = json!({
            "id":"A","name":"Work","assignments":{"btn:1":"profile:B","btn:10":"profile:gone","btn:13":"home"},
            "physical":{"knob:0:press":"profile:A","knob:1:press":"profile_next","phys:1":"profile:B","knob:2:left":"volume_down"},
            "home_pages":[[folder]],"folder_trash":[{"folder":folder}]
        });
        for format in [1, 2] {
            let mut cfg = json!({
                "layout_format":format,
                "inputs":{"btn:0":"profile:B","knob:1:press":"profile:B","outside":"profile:B"},
                "input_actions":{"knob:2:press":"profile:C","phys:0":"up"},
                "home_layout":["profile:A","machines"],
                "profiles":{"active":"A","items":[profile,{"id":"B"}],"trash":[profile]}
            });
            cfg["profiles"]["trash"][0]["id"] = json!("C");
            domain::profile::normalize(&mut cfg, &RULES);
            assert_eq!(cfg["inputs"], json!({"outside":"profile:B"}));
            assert_eq!(cfg["input_actions"], json!({"phys:0":"up"}));
            assert_eq!(cfg["home_layout"], json!(["", "machines"]));
            assert_eq!(
                cfg["profiles"]["items"][1]["physical"],
                json!({"phys:0":"up"})
            );
            for bucket in ["items", "trash"] {
                let p = &cfg["profiles"][bucket][0];
                assert_eq!(p["assignments"], json!({"btn:13":"home"}));
                assert_eq!(
                    p["physical"],
                    json!({"knob:1:press":"profile_next","knob:2:left":"volume_down"})
                );
                for f in [&p["home_pages"][0][0], &p["folder_trash"][0]["folder"]] {
                    assert_eq!(f["name"], "profile:B");
                    let row = &f["pages"][0][0]["pages"][0];
                    assert_eq!(row[0], "");
                    assert_eq!(row[1], "profile_next");
                    assert_eq!(row[2], page[2]);
                }
            }
            let once = cfg.clone();
            domain::profile::normalize(&mut cfg, &RULES);
            assert_eq!(cfg, once);
        }
    }

    #[test]
    fn an_unassigned_wide_key_is_the_exit_its_long_press_provides() {
        let app = json!({"type":"app","name":"Example","path":"/Applications/Example.app"});
        let mut folder = json!({"name":"Dev","pages":[vec![""; 10], vec![""; 10]]});
        folder["pages"][0][9] = json!("up");
        folder["pages"][0][8] = json!("page_next");
        let mut profile =
            json!({"home_pages":[[folder]],"assignments":{"btn:10":app,"btn:11":app,"btn:12":app}});
        for extra in [false, true] {
            assert!(domain::navigation::validate_navigation(&profile, extra).is_ok());
        }
        for covered in [json!("none"), json!("volume_up"), app.clone()] {
            profile["assignments"]["btn:13"] = covered;
            let err = domain::navigation::validate_navigation(&profile, false).unwrap_err();
            assert!(format!("{err:?}").contains("Dev page 2"), "{err:?}");
        }
        profile["assignments"]["btn:13"] = json!("up");
        assert!(domain::navigation::validate_navigation(&profile, false).is_ok());
    }

    #[test]
    fn navigation_validates_combined_draft_and_all_nested_page_paths() {
        let blank = json!(vec![""; 10]);
        let mut pages = json!([blank]);
        pages[0][0] = json!({"name":"parent","pages":[blank]});
        let parent = &mut pages[0][0]["pages"][0];
        parent[9] = json!("up");
        parent[1] = json!({"name":"child","pages":[blank,blank,blank]});
        let child = &mut parent[1]["pages"];
        child[0][1] = json!("home");
        child[1][2] = json!("page_next");
        child[2][3] = json!("page_prev");
        let mut cfg = json!({});
        domain::profile::normalize(&mut cfg, &RULES);
        // A format-1 config: key 2 may still hold a profile key there.
        cfg.as_object_mut().unwrap().remove("layout_format");
        let mut draft = json!({"home_pages":pages,"assignments":{
            "btn:10":"none","btn:11":"volume_up","btn:12":"none","btn:13":"none","btn:1":"home"
        }});
        let original = cfg.clone();
        let err = assignments(&mut cfg, &draft, false).unwrap_err();
        assert_eq!(err.status, 422);
        assert!(String::from_utf8(err.body)
            .unwrap()
            .contains("child page 2"));
        assert_eq!(cfg, original);
        draft["home_pages"][0][0]["pages"][0][1]["pages"][2][3] = json!("page_next");
        // On the last page Next cannot reach the exit on the first page.
        assert!(assignments(&mut cfg, &draft, false).is_err());
        draft["home_pages"][0][0]["pages"][0][1]["pages"][2][3] = json!("up");
        assert!(assignments(&mut cfg, &draft, false).is_ok());
        assert!(assignments(&mut cfg, &json!({"home_pages":pages}), false).is_err());
        for i in 10..14 {
            for id in ["home", "up"] {
                draft["home_pages"] = pages.clone();
                draft["assignments"][format!("btn:{i}")] = json!(id);
                assert!(assignments(&mut cfg, &draft, false).is_ok());
                draft["assignments"][format!("btn:{i}")] = json!("none");
            }
        }
        for slot in [
            "phys:0",
            "phys:1",
            "knob:0:press",
            "knob:1:press",
            "knob:2:press",
        ] {
            for id in ["home", "up"] {
                let mut cfg = original.clone();
                draft["global_assignments"] = json!({slot:id});
                assert!(assignments(&mut cfg, &draft, true).is_ok());
                let saved = cfg.clone();
                assert!(
                    assignments(&mut cfg, &json!({"global_assignments":{slot:"none"}}), true)
                        .is_err()
                );
                assert!(assignments(&mut cfg, &json!({"home_pages":pages}), false).is_err());
                assert_eq!(cfg, saved);
            }
        }
        assert!(assignments(
            &mut cfg,
            &json!({"global_assignments":{"knob:0:left":"home"}}),
            true
        )
        .is_err());
        assert!(assignments(&mut cfg, &json!({"assignments":{}}), false).is_ok());
    }
}

#[test]
fn web_state_keeps_numeric_page_ids_and_blank_machine_detail_name() {
    let names = [
        (Page::Home, "Home"),
        (Page::Summary, "Summary"),
        (Page::Limits, "Limits"),
        (Page::Machines, "Machines"),
        (Page::Stocks, "Stocks"),
    ];
    let mut screen = Screen::default();
    for page in Page::ALL {
        screen.publish(
            page,
            None,
            true,
            &deck::Tiles::new(),
            &deck::Wide::default(),
            BTreeMap::new(),
        );
        let state = screen.state();
        assert_eq!(state["page"], json!(page.id()), "{page:?}");
        let name = names.iter().find(|(p, _)| *p == page).map(|(_, n)| *n);
        assert_eq!(state["page_name"].as_str(), name, "{page:?}");
        let mut app = App::new(json!({}));
        app.preview(page, 0);
        assert_eq!(live_state(&app, false)["page"], json!(page.id()));
    }
}

#[test]
fn live_and_screen_views_share_one_location_until_the_deck_moves_on() {
    let dir = tempfile::tempdir().unwrap();
    let blank = json!(vec![""; 10]);
    let mut home = blank.clone();
    home[4] = json!({"name":"Dev","pages":[blank.clone(), blank]});
    let mut cfg =
        json!({"ui_lang":"en","profiles":{"active":"A","items":[{"id":"A","home_pages":[home]}]}});
    let mut dashboard = Dashboard::new(
        dir.path().join("config.json"),
        dir.path().join("media"),
        &mut cfg,
    );
    let mut app = App::new(cfg);
    let deck = |dashboard: &mut Dashboard, app: &mut App, connected| {
        let req = ApiRequest {
            method: Method::Get,
            path: "/api/deck".into(),
            body: Value::Null,
            confirm_trash_full: false,
            rev: None,
        };
        let reply = dashboard.api(req, app, connected).0;
        serde_json::from_slice::<Value>(&reply.body).unwrap()
    };
    // Disconnected: no location on either side.
    assert_eq!(
        deck(&mut dashboard, &mut app, false)["live"]["view"],
        Value::Null
    );
    assert_eq!(dashboard.screen.state()["view"], Value::Null);

    // The plan's example: the second page of the folder in home slot 5.
    // Open the folder, then the next page (key 13).
    for index in [4, 12] {
        for action in [1, 0] {
            app.handle(
                Event {
                    index,
                    encoder: false,
                    action,
                },
                false,
            );
        }
    }
    dashboard.publish(&mut app, true);
    let live = deck(&mut dashboard, &mut app, true)["live"]["view"].clone();
    assert_eq!(live["profile_id"], "A");
    assert_eq!(live["page"], 0);
    assert_eq!(live["folder_path"], json!([[0, 4]]));
    assert_eq!(live["layout_page"], 1);
    // Right after the move the completed screen is still unknown.
    assert_eq!(dashboard.screen.state()["view"], Value::Null);
    let view = app.view().cloned();
    dashboard.screen.publish(
        Page::Home,
        view.as_ref(),
        true,
        &deck::Tiles::new(),
        &deck::Wide::default(),
        BTreeMap::new(),
    );
    assert_eq!(dashboard.screen.state()["view"], live);

    // The deck goes up; the live view moves first and no longer matches the screen.
    app.reset_home();
    dashboard.publish(&mut app, true);
    let moved = deck(&mut dashboard, &mut app, true)["live"]["view"].clone();
    assert_ne!(moved["view_id"], live["view_id"]);
    assert_eq!(moved["folder_path"], json!([]));
    assert_eq!(dashboard.screen.state()["view"], live);

    dashboard.screen.clear();
    assert_eq!(dashboard.screen.state()["view"], Value::Null);
}
