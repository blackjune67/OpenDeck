use super::*;
use crate::deck::Event;
use serde_json::json;

fn fast(done: Done) -> Completion {
    Ok((done, TransferTime::default()))
}

fn ready() -> (Output, Receiver<Command>, mpsc::Sender<Completion>) {
    let (mut out, commands, results) = Output::channels(80);
    out.applied = Some(80);
    out.clock_due = Instant::now() + KEEPALIVE;
    (out, commands, results)
}

fn screen(commands: &Receiver<Command>, page: u8) -> Done {
    let Command::Screen(frame, _) = commands.try_recv().unwrap() else {
        panic!("expected screen")
    };
    assert_eq!(frame.page.id(), page);
    Done::Screen(Sent {
        frame,
        icons: Icons::new(),
        preview: None,
        trace_id: None,
    })
}

fn fail() -> anyhow::Error {
    hidapi::HidError::HidApiError {
        message: "IOHIDDeviceSetReport failed: (0xE00002BC)".into(),
    }
    .into()
}

#[test]
fn animated_frames_change_only_the_clock_and_match_a_fresh_render() {
    let renderer = Renderer::new().unwrap();
    let mut cache = KeyCache::default();
    let (mut out, _commands, _results) = ready();
    let first = chrono::DateTime::from_timestamp_millis(1_800_000_000_100).unwrap();
    let second = first + chrono::Duration::milliseconds(750);
    for &style in presentation::clock::STYLES {
        let mut app = App::new(json!({"ui_lang":"en","profiles":{"active":"A","items":[
            {"id":"A","clock_style":style}
        ]}}));
        app.go(Page::Summary);
        app.data.llms = crate::features::usage::fixtures(&json!({}));
        out.update(&app, first);
        let original = out.wanted.clone().unwrap();
        let mut before = cache.render(&renderer, &original).unwrap();
        out.animate_clock(&app, second, Instant::now());
        let updated = out.wanted.as_ref().unwrap();
        assert!(
            **updated == Frame::new(&app, second),
            "{style}: the animated clock should match a fresh render"
        );
        let mut after = cache.render(&renderer, updated).unwrap();
        assert!(after == renderer.icons(&updated.tiles, &updated.wide).unwrap());
        assert!(before.remove(&13) != after.remove(&13), "{style}");
        assert!(before == after);
    }
}

#[test]
fn dashboard_clock_is_stable_until_the_next_minute() {
    let start = chrono::DateTime::UNIX_EPOCH;
    for &style in presentation::clock::STYLES {
        let app = App::new(json!({"profiles":{"active":"A","items":[
            {"id":"A","clock_style":style}
        ]}}));
        let first = Frame::new(&app, start);
        let later = Frame::new(&app, start + chrono::Duration::milliseconds(59_900));
        let next = Frame::new(&app, start + chrono::Duration::minutes(1));
        assert!(later.only_clock_changed(&first), "{style}");
        assert!(next.clock_preview != later.clock_preview, "{style}");
        assert!(!next.only_clock_changed(&later), "{style}");
    }
}

#[test]
fn folder_clock_waits_for_completion_and_wide_release_without_publishing_ticks() {
    let wall = chrono::DateTime::UNIX_EPOCH;
    let later = wall + chrono::Duration::milliseconds(12_300);
    for &style in presentation::clock::STYLES {
        let (mut out, commands, results) = ready();
        let mut app = App::new(json!({"profiles":{"active":"A","items":[{
            "id":"A", "clock_style":style,
            "home_pages":[[{"name":"Dev","pages":[["summary","up"]]}]]
        }]}}));
        let key = |app: &mut App, index, action| {
            app.handle(
                Event {
                    index,
                    encoder: false,
                    action,
                },
                false,
            );
            app.sync_view(true, 0);
        };
        app.sync_view(true, 0);
        out.update(&app, wall);
        out.sent = out.wanted.clone();
        key(&mut app, 0, 1);
        key(&mut app, 0, 0);
        assert!(!app.nav().folder_path.is_empty() && app.clock_visible());
        let mut at = Instant::now();
        let arrival = wall + chrono::Duration::seconds(8);
        out.update(&app, arrival);
        out.poll(at).unwrap();
        let folder = screen(&commands, 0);
        at += Duration::from_secs(1);
        out.animate_clock(&app, later, at);
        results.send(fast(folder)).unwrap();
        let initial = out.poll(at).unwrap().unwrap().frame;
        let expected = if style == "flip" {
            arrival + chrono::Duration::milliseconds(900)
        } else {
            arrival
        };
        assert!(initial.wide == Frame::new(&app, expected).wide, "{style}");
        assert!(initial.clock_preview.as_deref() != Some(initial.wide()));
        at += Duration::from_millis(349);
        out.animate_clock(&app, later, at);
        out.update(&app, later);
        out.poll(at).unwrap();
        assert!(commands.try_recv().is_err());
        assert!(!out.animation_pending());
        at += Duration::from_millis(1);
        out.animate_clock(&app, later, at);
        out.poll(at).unwrap();
        let Command::Wide(frame) = commands.try_recv().unwrap() else {
            panic!("{style}")
        };
        assert!(frame.only_clock_changed(&initial));
        assert!(frame.wide == Frame::new(&app, later).wide);
        results.send(fast(Done::Animation(frame))).unwrap();
        assert!(out.poll(at).unwrap().is_none());

        at += Duration::from_secs(1);
        key(&mut app, 13, 1);
        out.update(&app, wall);
        out.animate_clock(&app, wall, at);
        out.poll(at).unwrap();
        assert!(commands.try_recv().is_err());
        // A required minute rollover still passes while held.
        let minute = wall + chrono::Duration::minutes(1);
        out.update(&app, minute);
        out.poll(at).unwrap();
        results.send(fast(screen(&commands, 0))).unwrap();
        let rollover = out.poll(at).unwrap().unwrap().frame;
        assert!(rollover.clock_preview != initial.clock_preview);
        key(&mut app, 13, 0);
        out.update(&app, minute + chrono::Duration::seconds(2));
        out.poll(at + FRAME_GAP).unwrap();
        assert!(matches!(commands.try_recv(), Ok(Command::Wide(_))));
    }
}

#[test]
fn returning_to_parent_reuses_keys_but_draws_the_current_clock() {
    let renderer = Renderer::new().unwrap();
    let mut cache = KeyCache::default();
    let mut app = App::new(json!({"home_layout":[{"name":"Dev","pages":[["up"]]}]}));
    let wall = chrono::DateTime::UNIX_EPOCH;
    let home = Frame::new(&app, wall);
    cache.render(&renderer, &home).unwrap();
    app.handle(
        Event {
            index: 0,
            encoder: false,
            action: 1,
        },
        false,
    );
    assert!(!app.nav().folder_path.is_empty());
    cache.render(&renderer, &Frame::new(&app, wall)).unwrap();
    app.reset_home();
    let parent = Frame::new(&app, wall + chrono::Duration::minutes(1));
    let icons = cache.render(&renderer, &parent).unwrap();
    assert!(cache.contains(&home));
    assert!(icons == renderer.icons(&parent.tiles, &parent.wide).unwrap());
}

#[test]
fn only_successive_clock_ticks_use_the_fast_path() {
    let (mut out, commands, results) = ready();
    let mut app = App::new(json!({"ui_lang":"ko"}));
    let wall = chrono::DateTime::UNIX_EPOCH;
    let mut at = Instant::now();
    out.update(&app, wall);
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    out.poll(at).unwrap();

    out.animate_clock(
        &app,
        wall + chrono::Duration::milliseconds(200),
        Instant::now(),
    );
    out.poll(at + WIDE_GAP).unwrap();
    assert!(
        commands.try_recv().is_err(),
        "rest after the initial full page"
    );
    at += FRAME_GAP;
    out.poll(at).unwrap();
    let Command::Wide(frame) = commands.try_recv().unwrap() else {
        panic!("expected a clock-only write")
    };
    out.animate_clock(
        &app,
        wall + chrono::Duration::milliseconds(267),
        Instant::now(),
    );
    results.send(fast(Done::Animation(frame))).unwrap();
    assert!(
        out.poll(at).unwrap().is_none(),
        "clock tick must not publish to the web"
    );
    at += WIDE_GAP;
    out.poll(at).unwrap();
    let Command::Wide(frame) = commands.try_recv().unwrap() else {
        panic!("expected the next clock tick")
    };
    // A page change while the worker is busy must supersede the pending tick.
    out.animate_clock(
        &app,
        wall + chrono::Duration::milliseconds(334),
        Instant::now(),
    );
    app.go(Page::Stocks);
    out.update(&app, wall);
    results.send(fast(Done::Animation(frame))).unwrap();
    assert!(
        out.poll(at).unwrap().is_none(),
        "clock tick must not publish to the web"
    );
    out.poll(at + WIDE_GAP).unwrap();
    screen(&commands, 6);
}

#[test]
fn folders_that_look_alike_still_publish_the_location_they_were_drawn_for() {
    let (mut out, commands, results) = ready();
    let blank = json!(vec![""; 10]);
    let mut inner = blank.clone();
    inner[0] = json!("stocks");
    let mut home = blank.clone();
    home[0] = json!({"name":"Dev","pages":[inner.clone()]});
    home[1] = json!({"name":"Media","pages":[inner]});
    let mut app = App::new(json!({"ui_lang":"en","profiles":{"active":"A","items":[
        {"id":"A","home_pages":[home]}
    ]}}));
    let open = |app: &mut App, key: u8| {
        app.reset_home();
        for action in [1, 0] {
            app.handle(
                Event {
                    index: key,
                    encoder: false,
                    action,
                },
                false,
            );
        }
        app.sync_view(true, 0);
    };
    let wall = chrono::DateTime::UNIX_EPOCH;
    let mut at = Instant::now();
    open(&mut app, 0);
    let dev = app.view().cloned().unwrap();
    assert_eq!(dev.folder_path, [(0, 0)]);
    out.update(&app, wall);
    out.poll(at).unwrap();
    let first = screen(&commands, 0);
    // The deck moves on to the look-alike folder while the first write is in flight.
    open(&mut app, 1);
    let media = app.view().cloned().unwrap();
    out.update(&app, wall);
    let wanted = out.wanted.clone().unwrap();
    let Done::Screen(sent) = &first else {
        unreachable!()
    };
    assert!(
        sent.frame.tiles == wanted.tiles,
        "the two folders draw alike"
    );
    assert!(!wanted.only_clock_changed(&sent.frame));
    results.send(fast(first)).unwrap();
    let done = out.poll(at).unwrap().unwrap();
    assert_eq!(
        done.frame.view.as_ref(),
        Some(&dev),
        "late frame keeps its own location"
    );
    at += FRAME_GAP;
    out.poll(at).unwrap();
    // A full screen, not a clock-only write, so the new location is published.
    let next = screen(&commands, 0);
    results.send(fast(next)).unwrap();
    let done = out.poll(at).unwrap().unwrap();
    assert_eq!(done.frame.view.as_ref(), Some(&media));
    // A clock tick on the old location does not touch a frame for the new one.
    let before = out.wanted.clone().unwrap();
    open(&mut app, 0);
    out.animate_clock(&app, wall + chrono::Duration::seconds(1), Instant::now());
    assert!(Arc::ptr_eq(&before, out.wanted.as_ref().unwrap()));
}

#[test]
fn failed_partial_write_restores_once_then_updates_only_at_rollover() {
    let (mut out, commands, results) = ready();
    let app = App::new(json!({"ui_lang":"en"}));
    let wall = chrono::DateTime::UNIX_EPOCH;
    let mut at = Instant::now();
    out.update(&app, wall);
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    out.poll(at).unwrap();
    out.animate_clock(&app, wall + chrono::Duration::seconds(1), Instant::now());
    at += FRAME_GAP;
    out.poll(at).unwrap();
    assert!(matches!(commands.try_recv(), Ok(Command::Wide(_))));
    results
        .send(Err(anyhow::anyhow!("partial update unsupported")))
        .unwrap();
    out.poll(at).unwrap();
    assert!(commands.try_recv().is_err());
    at += RECOVERY;
    out.poll(at).unwrap();
    assert!(matches!(commands.try_recv(), Ok(Command::Clock)));
    results.send(fast(Done::Clock)).unwrap();
    out.poll(at).unwrap();
    at += FRAME_GAP;
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    let restored = out.poll(at).unwrap().unwrap().frame;
    assert!(restored.clock_preview.as_deref() == Some(restored.wide()));
    for n in 2..=3 {
        at += FRAME_GAP;
        let later = wall + chrono::Duration::seconds(n);
        out.animate_clock(&app, later, Instant::now());
        out.update(&app, later);
        out.poll(at).unwrap();
        assert!(commands.try_recv().is_err());
    }
    out.update(&app, wall + chrono::Duration::minutes(1));
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    assert!(out.poll(at).unwrap().is_some());
    assert!(ready().0.partial_enabled);
}

#[test]
fn clock_ticks_do_not_replace_dedicated_views_or_key_bindings() {
    let (mut out, _commands, _results) = ready();
    let mut app = App::new(json!({"profiles":{"active":"A","items":[{"id":"A"}]}}));
    let mut unchanged = |app: &App| {
        out.update(app, chrono::DateTime::UNIX_EPOCH);
        let before = out.wanted.clone().unwrap();
        out.animate_clock(
            app,
            chrono::DateTime::from_timestamp(2, 0).unwrap(),
            Instant::now(),
        );
        assert!(Arc::ptr_eq(&before, out.wanted.as_ref().unwrap()));
    };
    for page in [Page::Stocks, Page::MachineDetail] {
        app.go(page);
        unchanged(&app);
    }
    app.go(Page::Summary);
    app.data.llms = crate::features::usage::fixtures(&json!({}));
    for action in [1, 0] {
        app.handle(
            Event {
                index: 13,
                action,
                encoder: false,
            },
            false,
        );
    }
    assert!(!app.clock_visible());
    unchanged(&app);
    for action in [1, 0] {
        app.handle(
            Event {
                index: 13,
                action,
                encoder: false,
            },
            false,
        );
    }
    assert!(app.clock_visible());
    for action in [1, 0] {
        app.handle(
            Event {
                index: 0,
                action,
                encoder: false,
            },
            false,
        );
    }
    assert!(app.nav().limit_focus.is_some());
    unchanged(&app);
    app.go(Page::Home);
    app.message("Notification", vec![], 10);
    unchanged(&app);
    app.go(Page::Summary);
    app.go(Page::Home);
    for action in ["up", "none", "volume_up"] {
        app.cfg["profiles"]["items"][0]["assignments"]["btn:13"] = json!(action);
        unchanged(&app);
    }
}

#[test]
fn blocked_writer_keeps_only_latest_home_and_serializes_controls() {
    let (mut out, commands, results) = ready();
    let mut app = App::new(json!({"ui_lang":"ko"}));
    let now = Instant::now();
    let mut at = now;
    let time = chrono::DateTime::from_timestamp(1700000000, 0).unwrap();
    app.go(Page::Summary);
    out.update(&app, time);
    out.poll(now).unwrap();
    let first = screen(&commands, 1);
    for key in [12, 12, 10, 11] {
        at += Duration::from_secs(2);
        for action in [1, 0] {
            app.handle(
                Event {
                    index: key,
                    encoder: false,
                    action,
                },
                false,
            );
        }
        out.update(&app, time);
        out.brightness(50);
        assert!(out.poll(at).unwrap().is_none());
        assert!(commands.try_recv().is_err());
    }
    results.send(fast(first)).unwrap();
    assert_eq!(out.poll(at).unwrap().unwrap().frame.page, Page::Summary);
    assert!(
        commands.try_recv().is_err(),
        "reserve the next frame for home"
    );
    at += FRAME_GAP;
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    let home = out.poll(at).unwrap().unwrap().frame;
    assert_eq!(
        [0, 1, 2, 3, 5].map(|i| home.tiles[&i].title.as_str()),
        ["요약", "머신", "주식", "", ""]
    );
    assert!(matches!(commands.try_recv(), Ok(Command::Brightness(50))));
    results.send(fast(Done::Brightness(50))).unwrap();
    out.poll(at).unwrap();
    assert!(matches!(commands.try_recv(), Ok(Command::Clock)));
    results.send(fast(Done::Clock)).unwrap();
    out.poll(at + FRAME_GAP).unwrap();
    assert!(commands.try_recv().is_err());
}

#[test]
fn failure_probes_before_redrawing_even_if_home_was_previously_sent() {
    let (mut out, commands, results) = ready();
    let mut app = App::new(json!({}));
    let mut at = Instant::now();
    out.update(&app, chrono::DateTime::UNIX_EPOCH);
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    out.poll(at).unwrap();
    at += FRAME_GAP;
    app.go(Page::Machines);
    out.update(&app, chrono::DateTime::UNIX_EPOCH);
    out.poll(at).unwrap();
    screen(&commands, 4);
    results.send(Err(fail())).unwrap();
    assert!(out.poll(at).unwrap().is_none());
    app.go(Page::Home);
    out.update(&app, chrono::DateTime::UNIX_EPOCH);
    out.poll(at + FRAME_GAP).unwrap();
    assert!(commands.try_recv().is_err());
    at += RECOVERY;
    out.poll(at).unwrap();
    assert!(matches!(commands.try_recv(), Ok(Command::Clock)));
    results.send(fast(Done::Clock)).unwrap();
    out.poll(at).unwrap();
    assert!(commands.try_recv().is_err());
    out.poll(at + FRAME_GAP).unwrap();
    screen(&commands, 0);
}

fn delayed(done: Done, ms: u64) -> Completion {
    let elapsed = Duration::from_millis(ms);
    Ok((
        done,
        TransferTime {
            elapsed,
            longest_write: elapsed,
        },
    ))
}

#[test]
fn stalled_wide_write_probes_without_replaying_ticks_or_losing_navigation() {
    let (mut out, commands, results) = ready();
    let mut app = App::new(json!({"ui_lang":"ko"}));
    let wall = chrono::DateTime::UNIX_EPOCH;
    let mut at = Instant::now();
    out.update(&app, wall);
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    out.poll(at).unwrap();

    at += FRAME_GAP;
    out.animate_clock(&app, wall + chrono::Duration::seconds(1), Instant::now());
    out.poll(at).unwrap();
    let Command::Wide(frame) = commands.try_recv().unwrap() else {
        panic!()
    };
    out.animate_clock(&app, wall + chrono::Duration::seconds(2), Instant::now());
    results.send(delayed(Done::Animation(frame), 1000)).unwrap();
    at += Duration::from_secs(1);
    assert!(out.poll(at).unwrap().is_none());
    assert_eq!(out.pacing.rate, Rate::Paused);
    assert!(!out.animation_pending());
    assert!(matches!(commands.try_recv(), Ok(Command::Clock)));

    // Two inputs while the first probe is still in flight.
    for page in [Page::Machines, Page::Stocks] {
        app.go(page);
        out.update(&app, wall);
        out.poll(at + FRAME_GAP).unwrap();
        assert!(commands.try_recv().is_err());
    }
    results.send(delayed(Done::Clock, 986)).unwrap();
    at += Duration::from_millis(986);
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 6))).unwrap();
    assert_eq!(out.poll(at).unwrap().unwrap().frame.page, Page::Stocks);
    assert_eq!(out.pacing.rate, Rate::Paused);

    app.reset_home();
    at += FRAME_GAP;
    out.update(&app, wall);
    out.poll(at).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    out.poll(at).unwrap();
    out.animate_clock(&app, wall + chrono::Duration::seconds(10), Instant::now());
    assert!(!out.animation_pending());
    out.update(&app, wall + chrono::Duration::seconds(11));
    out.poll(at + FRAME_GAP).unwrap();
    assert!(commands.try_recv().is_err());
    for expected in [Rate::Paused, Rate::One] {
        at += KEEPALIVE;
        out.poll(at).unwrap();
        assert!(matches!(commands.try_recv(), Ok(Command::Clock)));
        results.send(fast(Done::Clock)).unwrap();
        out.poll(at).unwrap();
        assert_eq!(out.pacing.rate, expected);
    }
    assert!(commands.try_recv().is_err(), "discard stale redraw");
    out.animate_clock(&app, wall + chrono::Duration::seconds(13), at);
    out.poll(at).unwrap();
    assert!(matches!(commands.try_recv(), Ok(Command::Wide(_))));
}

#[test]
fn folder_and_parent_precede_keepalives_even_after_slow_successful_writes() {
    for stalled in [false, true] {
        let (mut out, commands, results) = ready();
        let blank = json!(vec![""; 10]);
        let mut home = blank.clone();
        home[0] = json!({"name":"개발","pages":[blank]});
        let mut app = App::new(json!({"profiles":{"active":"A","items":[
            {"id":"A","home_pages":[home],"assignments":{"btn:11":"up"}}
        ]}}));
        let wall = chrono::DateTime::UNIX_EPOCH;
        let mut at = Instant::now();
        app.sync_view(true, 0);
        out.update(&app, wall);
        out.poll(at).unwrap();
        results.send(fast(screen(&commands, 0))).unwrap();
        out.poll(at).unwrap();
        at += FRAME_GAP;
        if stalled {
            out.animate_clock(&app, wall + chrono::Duration::seconds(1), Instant::now());
            out.poll(at).unwrap();
            let Command::Wide(frame) = commands.try_recv().unwrap() else {
                panic!()
            };
            at += Duration::from_millis(8027);
            results.send(delayed(Done::Animation(frame), 8027)).unwrap();
        } else {
            out.clock_due = at;
        }
        app.handle(
            Event {
                index: 0,
                encoder: false,
                action: 1,
            },
            true,
        );
        app.sync_view(true, 0);
        out.update(&app, wall + chrono::Duration::seconds(9));
        out.poll(at).unwrap();
        if stalled {
            assert!(commands.try_recv().is_err(), "wait only for the wide gap");
            at += WIDE_GAP;
            out.poll(at).unwrap();
        }
        let folder = screen(&commands, 0);
        results
            .send(if stalled {
                delayed(folder, 938)
            } else {
                fast(folder)
            })
            .unwrap();
        let sent = out.poll(at).unwrap().unwrap();
        assert_eq!(sent.frame.view.as_ref().unwrap().folder_path, [(0, 0)]);
        assert!(matches!(commands.try_recv(), Ok(Command::Clock)));
        // Up arrives while that keepalive is blocking. A slow response
        // must not trigger repeated probes ahead of the parent.
        app.handle(
            Event {
                index: 11,
                encoder: false,
                action: 1,
            },
            true,
        );
        app.sync_view(true, 0);
        out.update(&app, wall + chrono::Duration::seconds(10));
        at += Duration::from_millis(626);
        results.send(delayed(Done::Clock, 626)).unwrap();
        out.poll(at).unwrap();
        results.send(fast(screen(&commands, 0))).unwrap();
        let parent = out.poll(at).unwrap().unwrap();
        assert!(parent.frame.view.as_ref().unwrap().folder_path.is_empty());
        assert_eq!(out.pacing.rate, Rate::Paused);
        out.poll(at + RECOVERY).unwrap();
        assert!(commands.try_recv().is_err());
    }
}

#[test]
fn dirty_redraw_respects_backoff_and_partial_write_capability() {
    for partial in [true, false] {
        let (mut out, commands, results) = ready();
        out.partial_enabled = partial;
        let app = App::new(json!({}));
        let wall = chrono::DateTime::UNIX_EPOCH;
        let mut at = Instant::now();
        out.update(&app, wall);
        out.poll(at).unwrap();
        results.send(fast(screen(&commands, 0))).unwrap();
        out.poll(at).unwrap();
        at += FRAME_GAP;
        out.update(&app, wall + chrono::Duration::seconds(1));
        out.poll(at).unwrap();
        if !partial {
            assert!(commands.try_recv().is_err());
            continue;
        }
        let Command::Wide(frame) = commands.try_recv().unwrap() else {
            panic!()
        };
        let done = Done::Animation(frame);
        results.send(delayed(done, 100)).unwrap();
        assert!(out.poll(at).unwrap().is_none());
        assert_eq!(out.pacing.rate, Rate::Five);
        out.update(&app, wall + chrono::Duration::seconds(2));
        out.poll(at + Duration::from_millis(199)).unwrap();
        assert!(commands.try_recv().is_err());
        out.poll(at + Duration::from_millis(200)).unwrap();
        assert!(commands.try_recv().is_ok());
    }
}

#[test]
fn persistent_failure_returns_to_reconnect() {
    let (mut out, commands, results) = ready();
    let mut at = Instant::now();
    out.clock_due = at;
    out.poll(at).unwrap();
    for n in 1..=4 {
        assert!(matches!(commands.try_recv(), Ok(Command::Clock)));
        results.send(Err(fail())).unwrap();
        if n == 4 {
            assert!(out.poll(at).is_err());
            return;
        }
        out.poll(at).unwrap();
        at += RECOVERY * n;
        out.poll(at).unwrap();
    }
}

#[test]
#[ignore = "requires exclusive D200 access; cycles the display for about a minute"]
fn sustained_page_writes() -> Result<()> {
    let cfg = crate::config::load_config(std::path::Path::new("config.json"))?;
    let mut app = App::new(cfg);
    let mut deck = crate::runtime::connect(&mut app)?;
    let start = Instant::now();
    let mut slowest = Duration::ZERO;
    let mut failures = 0;
    for n in 0..=300 {
        app.go(Page::ALL[n % 6]);
        deck.output.update(&app, chrono::Utc::now());
        let at = Instant::now();
        loop {
            deck.input.events()?;
            let before = deck.output.failures;
            let sent = deck.output.poll(Instant::now())?;
            failures += usize::from(deck.output.failures > before);
            if let Some(sent) = sent {
                assert_eq!(sent.frame.page, app.nav().page);
                break;
            }
            assert!(at.elapsed() < Duration::from_secs(10));
        }
        slowest = slowest.max(at.elapsed());
        if n % 30 == 0 {
            eprintln!(
                "frame={n} elapsed={:?} slowest={slowest:?} errors={failures}",
                start.elapsed()
            );
        }
    }
    assert_eq!(failures, 0);
    Ok(())
}

#[test]
fn arrows_navigate_on_press_once_even_with_overlapping_releases() {
    let mut app = App::new(json!({}));
    app.go(Page::Summary);
    for (index, action, page) in [
        (12, 1, 4),
        (12, 1, 4),
        (10, 1, 1),
        (12, 0, 1),
        (10, 0, 1),
        (12, 1, 4),
        (12, 0, 4),
    ] {
        app.handle(
            Event {
                index,
                encoder: false,
                action,
            },
            false,
        );
        assert_eq!(app.nav().page.id(), page, "key {index}, action {action}");
    }
}

/// Profile A shows a loaded GIF of `count` frames, each `bytes` long and 100 ms.
fn gif_app(count: usize, bytes: usize) -> App {
    gif_app_every(count, bytes, 100)
}

fn gif_app_every(count: usize, bytes: usize, delay: u32) -> App {
    use crate::features::wide_gif::{Animation, Loaded};
    let mut app = App::new(json!({"profiles":{"active":"A","items":[
        {"id":"A","clock_style":"gif"}
    ]}}));
    let frames = (0..count).map(|i| vec![i as u8; bytes]).collect();
    let animation = Animation::new(77, frames, vec![delay; count]).unwrap();
    app.data.wide_gif = Some(Loaded {
        profile: "A".into(),
        file: "wide.gif".into(),
        generation: 0,
        result: Ok(Arc::new(animation)),
    });
    app.sync_view(true, 0);
    app
}

fn gif_index(frame: &Frame) -> usize {
    frame.wide().picture_frame().expect("a GIF frame").index
}

#[test]
fn gif_frames_go_out_in_order_after_their_delay_and_their_delivery() {
    let wall = chrono::DateTime::UNIX_EPOCH;
    let (mut out, commands, results) = ready();
    let mut app = gif_app(3, 10);
    out.update(&app, wall);
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    out.poll(at(0)).unwrap();
    results.send(fast(screen(&commands, 0))).unwrap();
    let first = out.poll(at(0)).unwrap().unwrap().frame;
    assert_eq!(gif_index(&first), 0, "a screen starts with the first frame");
    // The dashboard shows the first frame too.
    assert!(first.clock_preview.as_deref() == Some(first.wide()));

    let wanted = |out: &Output| gif_index(out.wanted.as_ref().unwrap());
    let send = |out: &mut Output, ms| {
        out.poll(at(ms)).unwrap();
        let Command::Wide(frame) = commands.try_recv().unwrap() else {
            panic!("a frame is a wide-key transfer");
        };
        frame
    };
    out.animate_clock(&app, wall, at(10));
    out.animate_clock(&app, wall, at(109));
    assert_eq!(wanted(&out), 0, "each frame stays for its delay");
    out.animate_clock(&app, wall, at(110));
    assert_eq!(wanted(&out), 1);
    // The screen's frame gap still applies to the first transfer.
    let second = send(&mut out, 160);
    // A slow transfer holds the next frame back instead of skipping it.
    out.animate_clock(&app, wall, at(400));
    assert_eq!(wanted(&out), 1);
    results.send(fast(Done::Animation(second))).unwrap();
    assert!(
        out.poll(at(400)).unwrap().is_none(),
        "frames are not published"
    );
    out.animate_clock(&app, wall, at(400));
    assert_eq!(wanted(&out), 2);
    let third = send(&mut out, 420);
    results.send(fast(Done::Animation(third))).unwrap();
    out.poll(at(420)).unwrap();
    out.animate_clock(&app, wall, at(500));
    assert_eq!(wanted(&out), 0, "the frames wrap around");
    let wrapped = send(&mut out, 500);
    results.send(fast(Done::Animation(wrapped))).unwrap();
    out.poll(at(500)).unwrap();
    out.animate_clock(&app, wall, at(600));
    assert_eq!(wanted(&out), 1);

    // A redraw of the same place keeps playing where it is.
    out.update(&app, wall);
    assert_eq!(wanted(&out), 1);

    // Another place starts again from the first frame and waits after arriving.
    app.go(Page::Summary);
    app.sync_view(true, 0);
    out.update(&app, wall);
    assert_eq!(wanted(&out), 0);
    out.poll(at(600)).unwrap();
    results
        .send(fast(screen(&commands, Page::Summary.id())))
        .unwrap();
    out.poll(at(600)).unwrap();
    out.animate_clock(&app, wall, at(700));
    out.animate_clock(&app, wall, at(949));
    assert_eq!(wanted(&out), 0, "no frame within 350 ms of arriving");
    out.animate_clock(&app, wall, at(950));
    out.animate_clock(&app, wall, at(1049));
    assert_eq!(wanted(&out), 0, "the first frame then gets its own delay");
    out.animate_clock(&app, wall, at(1050));
    assert_eq!(wanted(&out), 1);
}

#[test]
fn gif_stays_on_its_first_frame_without_partial_writes() {
    let wall = chrono::DateTime::UNIX_EPOCH;
    let (mut out, _commands, _results) = ready();
    let app = gif_app(3, 10);
    out.partial_enabled = false;
    out.update(&app, wall);
    out.sent = out.wanted.clone();
    for ms in [0, 200, 400] {
        out.animate_clock(&app, wall, Instant::now() + Duration::from_millis(ms));
    }
    assert_eq!(gif_index(out.wanted.as_ref().unwrap()), 0);
}

#[test]
fn large_gif_frames_are_not_mistaken_for_a_slow_device() {
    let wall = chrono::DateTime::UNIX_EPOCH;
    // 80 KB is expected to take about 108 ms; a drawn clock taking that long is slow.
    let mut clock = App::new(json!({"profiles":{"active":"A","items":[{"id":"A"}]}}));
    clock.sync_view(true, 0);
    for (app, slowed) in [(gif_app(2, 80 * 1024), false), (clock, true)] {
        let (mut out, commands, results) = ready();
        out.update(&app, wall);
        out.sent = out.wanted.clone();
        let frame = out.wanted.clone().unwrap();
        out.dispatch(Command::Wide(frame.clone())).unwrap();
        commands.try_recv().unwrap();
        results.send(delayed(Done::Animation(frame), 108)).unwrap();
        out.poll(Instant::now()).unwrap();
        assert_eq!(out.pacing.rate != pacing::Rate::Normal, slowed);
    }
}

/// Frames sent in two seconds when the loop runs as the runtime does: a round every 16 ms,
/// animating on the clock's 15 fps tick or when a GIF frame is due.
fn frames_in_two_seconds(delay: u32) -> usize {
    let wall = chrono::DateTime::UNIX_EPOCH;
    let (mut out, commands, results) = ready();
    let app = gif_app_every(4, 10, delay);
    out.update(&app, wall);
    out.sent = out.wanted.clone();
    let start = Instant::now();
    let (mut tick, mut sent) = (None, 0);
    for round in 0..=125u64 {
        let elapsed = round * 16;
        let now = start + Duration::from_millis(elapsed);
        let frame = elapsed as i64 * presentation::clock::DEVICE_FPS / 1000;
        if tick.replace(frame) != Some(frame) || out.gif_frame_due(now) {
            out.animate_clock(&app, wall, now);
        }
        out.poll(now).unwrap();
        if let Ok(Command::Wide(frame)) = commands.try_recv() {
            sent += 1;
            results.send(fast(Done::Animation(frame))).unwrap();
            out.poll(now).unwrap();
        }
    }
    sent
}

#[test]
fn gif_frames_keep_their_own_delay_instead_of_the_clock_tick() {
    // 70 ms is the plan's test GIF: about 14 frames a second, not 7.5 (every other tick).
    assert!((26..=29).contains(&frames_in_two_seconds(70)));
    assert!((18..=20).contains(&frames_in_two_seconds(100)));
    assert!((28..=30).contains(&frames_in_two_seconds(66)));
}
