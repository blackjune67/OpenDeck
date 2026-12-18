use crate::app::{App, Page};
use crate::deck::{Device, Renderer};
use crate::features::market;
use crate::features::usage;
use crate::system::controls::LEVELS;
use crate::{presentation, util};
use serde_json::json;
use std::time::Duration;

#[test]
#[ignore = "requires an attached D200 and exclusive access to its HID interface"]
fn attached_d200_accepts_dashboard_pages_and_brightness() {
    let cfg = json!({"ui_lang":"en","device_brightness":80,"market":{"enabled":true}});
    let dev = Device::open(&cfg).unwrap();
    let renderer = Renderer::new().unwrap();
    let mut app = App::new(cfg);
    let quota = json!({
        "claude":{"rate_limits":{"five_hour":{"used_percentage":25},"seven_day":{"used_percentage":30}}},
        "codex":{"primary":{"used_percent":42},"secondary":{"used_percent":15}},
        "agy":{"status":"SUCCESS","command":{"data":{"groups":[{"name":"Default","buckets":[
            {"window":"5h","remaining_fraction":0.7},{"window":"weekly","remaining_fraction":0.8}
        ]}]}}}
    });
    app.data.llms = usage::fixtures(&quota);
    dev.keepalive().unwrap();
    for level in LEVELS {
        dev.brightness(level).unwrap();
        std::thread::sleep(Duration::from_millis(120));
    }
    dev.brightness(LEVELS[app.bright_idx()]).unwrap();
    let send = |app: &App| {
        let (tiles, wide) = presentation::render(app, util::now());
        dev.send(1, &renderer.bundle(&tiles, &wide).unwrap())
            .unwrap();
    };
    for page in Page::ALL.into_iter().filter(|p| *p != Page::Stocks) {
        app.preview(page, 0);
        send(&app);
    }
    for (view, item) in market::VIEWS.into_iter().enumerate() {
        let label = item.label();
        app.preview(Page::Stocks, view);
        app.data.market[view] = market::Snapshot {
            quotes: Some(vec![market::Quote {
                name: label.to_owned(),
                change: Some(1.2),
                price: "70,000".into(),
                ..Default::default()
            }]),
            indices: vec![
                market::Index {
                    name: "KOSPI".into(),
                    price: "3,000.00".into(),
                    change: Some(1.2),
                    status: "OPEN".into(),
                },
                market::Index {
                    name: "KOSDAQ".into(),
                    price: "1,000.00".into(),
                    change: Some(-0.5),
                    status: "OPEN".into(),
                },
            ],
            breadth: (100, 70),
            ..Default::default()
        };
        send(&app);
    }
    app.preview(Page::Home, 0);
    send(&app);
}

/// Plays `OPENDECK_TEST_GIF` on the wide key through the same output path as the runtime, for
/// `OPENDECK_TEST_SECONDS` (default 10), and prints the pacing it ended at. Quit OpenDeck and
/// Ulanzi Studio first.
#[test]
#[ignore = "requires an attached D200/D200X, exclusive HID access and OPENDECK_TEST_GIF"]
fn attached_deck_plays_a_wide_gif() {
    use crate::features::wide_gif::Loaded;
    use crate::integrations::wide_gif;
    use std::time::Instant;
    let path = std::env::var_os("OPENDECK_TEST_GIF").expect("OPENDECK_TEST_GIF");
    let seconds: u64 = std::env::var("OPENDECK_TEST_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);
    let converted = wide_gif::load(std::path::Path::new(&path)).unwrap();
    println!("{:?}", converted.report);
    let cfg = json!({"profiles":{"active":"A","items":[{"id":"A","clock_style":"gif"}]}});
    let device = Device::open(&cfg).unwrap();
    let mut app = App::new(cfg);
    app.data.wide_gif = Some(Loaded {
        profile: "A".into(),
        file: "wide.gif".into(),
        generation: 0,
        result: Ok(converted.into_animation().unwrap()),
    });
    app.sync_view(true, 0);
    let mut output = crate::system::screen::Output::start(device, 80).unwrap();
    output.update(&app, chrono::Utc::now());
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut tick = None;
    // The runtime's gate: the clock's 15 fps tick, or a GIF frame that is due.
    while Instant::now() < end {
        let wall = chrono::Utc::now();
        let frame = wall.timestamp_millis() * presentation::clock::DEVICE_FPS / 1000;
        if tick.replace(frame) != Some(frame) || output.gif_frame_due(Instant::now()) {
            output.animate_clock(&app, wall, Instant::now());
        }
        output.poll(Instant::now()).unwrap();
        // The runtime waits up to 16 ms for input between rounds.
        std::thread::sleep(Duration::from_millis(16));
    }
}
