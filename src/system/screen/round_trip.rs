//! Synthetic device, no USB, no personal config. The CPU sample stops before HID.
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
    let wall = chrono::DateTime::UNIX_EPOCH;
    let mut cache = KeyCache::default();
    let rendering = std::env::var_os("OPENDECK_BENCH_RENDER").is_some();
    let renderer = rendering.then(|| Renderer::new().unwrap());
    let mut samples = [vec![], vec![]];
    app.sync_view(true, 0);
    out.update(&app, wall);
    out.sent = out.wanted.clone();
    for round in 0..100 {
        for (direction, index) in [4, 9].into_iter().enumerate() {
            now += Duration::from_secs(1);
            let start = Instant::now();
            let before = app.view().unwrap().view_id.clone();
            for action in [1, 0] {
                app.handle(
                    Event {
                        index,
                        encoder: false,
                        action,
                    },
                    round % 2 == 0,
                );
            }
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
