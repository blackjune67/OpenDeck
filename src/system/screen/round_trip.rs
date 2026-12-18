//! Synthetic layout. The default tests never open USB or read personal config.
use super::*;
use crate::deck;
use crate::deck::Event;
use serde_json::json;

fn fixture() -> App {
    let blank = json!(vec![""; 10]);
    let mut dev = blank.clone();
    for i in 0..5 {
        dev[i] = json!({"type":"app","name":format!("Test{i}"),"path":format!("/synthetic/Test{i}.app")});
    }
    dev[5] = json!({"name":"Nested","pages":[blank]});
    dev[9] = json!("up");
    let mut home = blank.clone();
    home[3] = json!({"name":"Media","pages":[blank]});
    home[4] = json!({"name":"Dev","pages":[dev]});
    App::new(json!({"profiles":{"active":"A","items":[
        {"id":"A","clock_style":"calendar","home_pages":[home,blank]},
        {"id":"B","clock_style":"dial","home_pages":[blank]}
    ]}}))
}

#[test]
fn synthetic_folder_round_trips() {
    let mut app = fixture();
    let (mut out, commands, results) = Output::channels(80);
    out.applied = Some(80);
    let mut now = Instant::now();
    out.clock_due = now + Duration::from_secs(500);
    let mut wall = chrono::DateTime::UNIX_EPOCH;
    let mut cache = KeyCache::default();
    let mode = std::env::var("OPENDECK_BENCH_RENDER").ok();
    let rendering = mode.is_some();
    let renderer = rendering.then(|| Renderer::new().unwrap());
    let mut samples = [vec![], vec![]];
    app.sync_view(true, 0);
    out.update(&app, wall);
    out.sent = out.wanted.clone();
    for round in 0..100 {
        for (direction, index) in [4, 13].into_iter().enumerate() {
            now += Duration::from_secs(1);
            let before = app.view().unwrap().view_id.clone();
            let extra = round % 2 == 0;
            let key = |action| Event {
                index,
                encoder: false,
                action,
            };
            if index == 13 {
                app.handle(key(1), extra);
                out.update(&app, wall);
                out.poll(now).unwrap();
                assert!(commands.try_recv().is_err());
                app.elapse_wide_hold();
            }
            // The hold begins on the preceding screen. Time advances before
            // the release so a rollover is part of the next full manifest.
            if mode.as_deref() == Some("moving") {
                wall += chrono::Duration::milliseconds(1379);
            }
            let start = Instant::now();
            if index == 4 {
                app.handle(key(1), extra);
            }
            app.handle(key(0), extra);
            app.sync_view(true, 0);
            let view = app.view().unwrap();
            assert_ne!(view.view_id, before);
            assert_eq!(view.folder_path.len(), 1 - direction);
            out.update(&app, wall);
            out.trace_frame(Some(start));
            out.poll(now).unwrap();
            let Command::Screen(frame, Some(trace)) = commands.try_recv().unwrap() else {
                panic!("expected a complete manifest")
            };
            assert_eq!(trace.id, round * 2 + direction as u64 + 1);
            assert_eq!(frame.view.as_ref(), Some(view));
            assert_eq!(
                frame.tiles[&0].title,
                if direction == 0 { "Test0" } else { "" }
            );
            let icons = if let Some(renderer) = &renderer {
                if round > 0 {
                    assert!(cache.contains(&frame));
                }
                let icons = cache.render(renderer, &frame).unwrap();
                std::hint::black_box(deck::bundle_icons(&icons).unwrap());
                samples[direction].push(start.elapsed().as_micros());
                icons
            } else {
                Icons::new()
            };
            let sent = Sent {
                frame,
                icons,
                preview: None,
                trace_id: Some(trace.id),
            };
            results
                .send(Ok((Done::Screen(sent), TransferTime::default())))
                .unwrap();
            let completed = out.poll(now).unwrap().unwrap();
            assert_eq!(completed.frame.view.as_ref(), Some(view));
            assert!(commands.try_recv().is_err());
        }
    }
    if rendering {
        for (direction, times) in samples.iter_mut().enumerate() {
            times.sort_unstable();
            eprintln!(
                "synthetic pre-HID direction={direction} n=100 p50_us={} p95_us={} max_us={}",
                times[49], times[94], times[99]
            );
        }
    }
}

#[test]
fn burst_during_stalled_animation_sends_only_the_final_folder() {
    let mut app = fixture();
    let (mut out, commands, results) = Output::channels(80);
    out.applied = Some(80);
    let start = Instant::now();
    let wall = chrono::DateTime::UNIX_EPOCH;
    app.sync_view(true, 0);
    out.update(&app, wall);
    out.sent = out.wanted.clone();
    out.clock_due = start + KEEPALIVE;
    out.animate_clock(&app, wall + chrono::Duration::seconds(1), start);
    out.poll(start).unwrap();
    let Command::Wide(pending) = commands.try_recv().unwrap() else {
        panic!()
    };
    for key in [Some(4), None, Some(3), None, Some(4)] {
        if let Some(index) = key {
            for action in [1, 0] {
                app.handle(
                    Event {
                        index,
                        action,
                        encoder: false,
                    },
                    false,
                );
            }
        } else {
            app.reset_home();
        }
        app.sync_view(true, 0);
        out.update(&app, wall);
        out.trace_frame(Some(start));
        assert!(out.poll(start).unwrap().is_none());
        assert!(commands.try_recv().is_err());
    }
    let elapsed = Duration::from_millis(8027);
    results
        .send(Ok((
            Done::Animation(pending),
            TransferTime {
                elapsed,
                longest_write: Duration::from_secs(1),
            },
        )))
        .unwrap();
    let done = start + elapsed;
    assert!(out.poll(done).unwrap().is_none());
    assert!(commands.try_recv().is_err());
    out.poll(done + WIDE_GAP).unwrap();
    let Command::Screen(frame, Some(trace)) = commands.try_recv().unwrap() else {
        panic!()
    };
    assert_eq!(trace.id, 5);
    assert_eq!(trace.wait, "writer");
    assert_eq!(frame.view.as_ref(), app.view());
    assert_eq!(frame.view.as_ref().unwrap().folder_path, [(0, 4)]);
    assert_eq!(frame.tiles[&0].title, "Test0");
}

/// Exercise the real writer with synthetic input, outside the web runtime.
/// The optional scratch config must have Dev in slot 5 and a free wide key.
#[test]
#[ignore = "requires exclusive D200/D200X access for 100 folder round trips"]
fn attached_folder_round_trips() -> Result<()> {
    let mut app = match std::env::var_os("OPENDECK_TEST_CONFIG") {
        Some(path) => App::new(crate::config::load_config(std::path::Path::new(&path))?),
        None => fixture(),
    };
    let (mut device, product) = crate::runtime::connect(&mut app)?;
    let extra = crate::system::controls::model(&product, &app.cfg);
    let mut samples = [vec![], vec![]];
    let start = Instant::now();
    let mut failures = 0;
    for n in 0..=200 {
        let enter = n % 2 == 1;
        let key = |action| Event {
            index: if enter { 4 } else { 13 },
            action,
            encoder: false,
        };
        if n > 0 && !enter {
            app.handle(key(1), extra);
            device.output.update(&app, chrono::Utc::now());
            thread::sleep(Duration::from_millis(810));
        }
        let input = Instant::now();
        if n > 0 {
            if enter {
                app.handle(key(1), extra);
            }
            app.handle(key(0), extra);
        }
        app.sync_view(true, 0);
        assert_eq!(app.view().unwrap().folder_path.len(), usize::from(enter));
        device.output.update(&app, chrono::Utc::now());
        device.output.trace_frame(Some(start));
        loop {
            let before = device.output.failures;
            let result = device.output.poll(Instant::now())?;
            failures += usize::from(device.output.failures > before);
            if let Some(sent) = result {
                assert_eq!(sent.frame.view.as_ref(), app.view());
                if n > 0 {
                    samples[usize::from(!enter)].push(input.elapsed().as_millis());
                }
                break;
            }
            anyhow::ensure!(
                input.elapsed() < Duration::from_secs(30),
                "screen timeout at step {n}"
            );
            device.input.events()?;
        }
        // Leave time to observe clock motion, including any in-flight write.
        let visible = Instant::now();
        let mut last = visible;
        while visible.elapsed() < Duration::from_secs(1) {
            device.input.events()?;
            let now = Instant::now();
            if now.duration_since(last) >= Duration::from_secs(1) / 15 {
                device.output.animate_clock(&app, chrono::Utc::now(), now);
                last = now;
            }
            let before = device.output.failures;
            device.output.poll(now)?;
            failures += usize::from(device.output.failures > before);
        }
    }
    for (direction, times) in samples.iter_mut().enumerate() {
        times.sort_unstable();
        eprintln!("USB direction={direction} n=100 input_to_poll_ms p50={} p95={} max={} failures={failures}",times[49], times[94], times[99]);
    }
    assert_eq!(failures, 0);
    Ok(())
}
