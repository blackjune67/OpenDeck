use super::*;
use crate::{deck::Renderer, Event, Intent};
use std::sync::{Arc, Mutex};

struct Rig {
    app: App,
    dashboard: Dashboard,
    product: &'static str,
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
    let mut app = App::new(json!({"input_actions": {"btn:0": "page:3"}, "ui_lang": "en"}));
    let dashboard = Dashboard::new(dir.path().join("config.json"), &mut app.cfg);
    let live = dashboard.live.clone();
    dashboard.publish(&app, "D200X", true);
    let rig = Arc::new(Mutex::new(Rig {
        app,
        dashboard,
        product: "D200X",
        connected: true,
    }));
    let server_rig = rig.clone();
    let server = web::Web::start(0, live, move |req| {
        let mut rig = server_rig.lock().unwrap();
        let Rig {
            app,
            dashboard,
            product,
            connected,
        } = &mut *rig;
        dashboard.api(req, app, product, *connected).0
    })
    .unwrap();
    let base = format!("http://{}", server.addr());
    let state = request(&base, "GET", "/api/deck", Value::Null, 200);
    assert_eq!(
        state["model"],
        json!({"model":"D200X","source":"auto","extra_inputs":true})
    );
    assert_eq!(state["slots"].as_array().unwrap().len(), 25);
    assert_eq!(state["actions"].as_array().unwrap().len(), 15);
    assert_eq!(
        state["actions"][1],
        json!({"id":"page","label":"Go to page","directional":false,"prefix":true})
    );
    assert_eq!(state["global_assignments"]["knob:2:press"], "profile:C");
    let initial = request(&base, "GET", "/api/profiles/A", Value::Null, 200);
    assert_eq!(initial["assignments"]["btn:0"], "page:3");

    {
        let mut rig = rig.lock().unwrap();
        let previous = rig.app.cfg.clone();
        rig.app.cfg["ui_lang"] = json!("ko");
        rig.app.cfg["device_brightness"] = json!(20);
        crate::apply_config(&mut rig.app, &previous, None).unwrap();
        assert!(!rig.app.en);
        assert_eq!(crate::LEVELS[rig.app.bright_idx], 20);
        let previous = rig.app.cfg.clone();
        rig.app.cfg["ui_lang"] = json!("en");
        crate::apply_config(&mut rig.app, &previous, None).unwrap();
    }

    let draw = Renderer::new().unwrap();
    let render = || {
        let mut rig = rig.lock().unwrap();
        let (mut original, mut original_wide) = rig.app.render_page(0, false);
        crate::locale::render(&mut original, &mut original_wide, true);
        let (sent, wide) = rig.app.render(0, false);
        let icons = draw.icons(&sent, &wide).unwrap();
        let page = rig.app.page;
        rig.dashboard.screen.publish(page, true, &original, icons);
    };
    let icon = |i: u8| {
        use std::io::Read;
        let response = get(&format!("{base}/api/deck/screen/icon/{i}.png?rev=2"));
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
            "global_assignments": {"btn:0":"none","knob:0:left":"page_next"}
        }),
        422,
    );
    assert_eq!(
        invalid["errors"],
        json!({
            "phys:0":"not a display button slot","btn:9":"unknown profile: Z","btn:10":"action must be a non-empty string",
            "btn:11":"unknown action: missing","btn:0":"not a physical button / knob slot",
            "knob:0:left":"page_next is not a directional action (knob rotation accepts only directional actions)"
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
    render();
    assert_ne!(icon(0), before);
    let screen = request(&base, "GET", "/api/deck/screen", Value::Null, 200);
    assert_eq!(screen["page_name"], "Home");
    assert_eq!(screen["page"], 0);
    assert_eq!(screen["rev"], 2);
    assert_eq!(screen["keys"].as_array().unwrap().len(), 14);
    assert_eq!(screen["keys"][0]["title"], "Summary");
    assert_eq!(screen["keys"][0]["image"], false);
    assert_eq!(screen["keys"][0]["icon"], true);
    assert_eq!(screen["keys"][0]["rev"], 2);
    assert_eq!(screen["keys"][13]["rev"], 1);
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
        assert_eq!(app.page, 4);
    }
    let disk = crate::load_config(&dir.path().join("config.json")).unwrap();
    assert_eq!(
        disk["profiles"]["items"][0]["assignments"],
        json!({"btn:0":"page:4"})
    );
    assert_eq!(disk["input_actions"]["knob:0:left"], "volume_down");
}
