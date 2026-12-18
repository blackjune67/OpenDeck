//! 실제 조회·SSH·기기 없이 런타임의 결과 반영과 중복 방지를 시험한다.

use super::connection::Link;
use super::*;
use crate::app::{App, Intent};
use crate::features::usage as limits;
use crate::integrations::machines;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// 연결되지 않는 장치 ID. 실제 덱을 열지 않는다.
fn rig(cfg: Value) -> (tempfile::TempDir, Runtime, App) {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = cfg;
    cfg["device"] = json!({"vid": 65535, "pid": 65535, "interface": 0});
    let mut app = App::new(cfg);
    let dashboard = dashboard::Dashboard::new(
        dir.path().join("config.json"),
        dir.path().join("media"),
        &mut app.cfg,
    );
    let rt = Runtime::new(dir.path().to_path_buf(), dashboard);
    (dir, rt, app)
}

fn usage() -> Vec<limits::Llm> {
    limits::fixtures(&json!({"codex": {}}))
}

#[test]
fn results_from_an_older_config_are_dropped_without_reconnecting() {
    let (_dir, mut rt, mut app) = rig(json!({"codex": {"enabled": true}}));
    let started = app.cfg.clone();
    app.cfg["codex"]["enabled"] = json!(false);
    rt.pending.insert(Feed::Limits);
    rt.update(
        &mut app,
        Update::Collected(
            Feed::Limits,
            started,
            Box::new(Update::Limits(usage(), 1_800_000_000)),
        ),
    );
    assert!(app.data.llms.is_empty(), "stale result applied");
    // 연결이 없으면 다시 요청하지 않고 진행 표시만 푼다.
    assert!(rt.pending.is_empty());

    // 설정과 무관한 키만 바뀌었으면 결과를 쓴다.
    let started = app.cfg.clone();
    app.cfg["ui_lang"] = json!("en");
    rt.pending.insert(Feed::Limits);
    rt.update(
        &mut app,
        Update::Collected(
            Feed::Limits,
            started,
            Box::new(Update::Limits(usage(), 1_800_000_000)),
        ),
    );
    assert_eq!(app.data.llms.len(), 2);
    assert!(rt.pending.is_empty());
}

#[test]
fn finished_jobs_release_their_claim_and_refresh_once() {
    let (_dir, mut rt, mut app) = rig(json!({"machines": [{"name": "Remote", "ssh": "x"}]}));
    let machine = machines::configured(&app.cfg).remove(0);
    rt.running_cleanup.insert(machine.name.clone());
    // 이미 진행 중인 조회는 다시 시작하지 않는다.
    rt.pending.insert(Feed::Machines(None));
    rt.update(
        &mut app,
        Update::Cleanup(
            Box::new(machine),
            machines::Action::Trash,
            true,
            "ok".into(),
        ),
    );
    assert!(rt.running_cleanup.is_empty());
    assert!(rt.dry_running.is_empty(), "trash cleanup has no dry run");
    assert_eq!(app.toast().unwrap().0, "완료");
    assert_eq!(rt.pending.len(), 1);
}

#[test]
fn a_running_cleanup_ignores_repeated_requests() {
    let (_dir, mut rt, mut app) = rig(json!({
        "machines": [{"name": "Remote", "ssh": "opendeck-test.invalid", "mole": true}]
    }));
    let machine = machines::configured(&app.cfg).remove(0);
    rt.running_cleanup.insert(machine.name.clone());
    rt.apply(
        &mut app,
        Intent::Cleanup(Box::new(machine), machines::Action::ALL[0]),
    )
    .unwrap();
    assert!(rt.recv.recv_timeout(Duration::from_millis(300)).is_err());
}

#[test]
fn disabled_market_is_never_requested() {
    let (_dir, mut rt, app) = rig(json!({"market": {"enabled": false}}));
    rt.refresh(&app, Feed::Market(0));
    assert!(rt.pending.is_empty());
}

#[test]
fn market_config_change_clears_cached_views() {
    let (_dir, mut rt, mut app) = rig(json!({"market": {"enabled": false}}));
    app.data.market[2].breadth = (3, 4);
    let previous = app.cfg.clone();
    app.cfg["market"]["enabled"] = json!(true);
    rt.reload_config(&mut app, &previous).unwrap();
    assert_eq!(app.data.market[2].breadth, (0, 0));
    assert!(rt.pending.is_empty(), "no refresh without a deck");
}

#[test]
fn disconnect_waits_two_seconds_before_reconnecting() {
    let (_dir, mut rt, mut app) = rig(json!({}));
    let start = Instant::now();
    let mut link = Link::new(start);
    // 없는 장치라 연결에 실패하고, 실패 뒤에도 앱은 계속 돈다.
    assert!(!link.ensure(&mut rt, &mut app, start).unwrap());
    assert!(rt.deck.is_none());
    assert_eq!(link.retry, start + Duration::from_secs(2));
    // 재시도 전에는 다시 열지 않는다.
    assert!(!link
        .ensure(&mut rt, &mut app, start + Duration::from_millis(1999))
        .unwrap());
    assert_eq!(link.retry, start + Duration::from_secs(2));
    // 연결이 끊긴 시각부터 2초를 다시 센다.
    let lost = start + Duration::from_secs(10);
    link.disconnect(&mut rt, &mut app, anyhow::anyhow!("write failed"), lost);
    assert_eq!(link.retry, lost + Duration::from_secs(2));
    assert!(!link
        .ensure(&mut rt, &mut app, lost + Duration::from_millis(1999))
        .unwrap());
    assert_eq!(link.retry, lost + Duration::from_secs(2));
    assert!(!link
        .ensure(&mut rt, &mut app, lost + Duration::from_secs(2))
        .unwrap());
    assert_eq!(link.retry, lost + Duration::from_secs(4));
}

#[test]
fn results_started_before_an_agy_target_switch_are_dropped() {
    let (_dir, mut rt, mut app) = rig(json!({"agy": {"enabled": true, "host": "old-mac"}}));
    let started = app.cfg.clone();
    app.cfg["agy"]["host"] = json!("new-mac");
    rt.pending.insert(Feed::Limits);
    rt.update(
        &mut app,
        Update::Collected(
            Feed::Limits,
            started.clone(),
            Box::new(Update::Limits(usage(), 1_800_000_000)),
        ),
    );
    assert!(app.data.llms.is_empty());
    // 끄는 것도 같은 판정이다.
    app.cfg = started.clone();
    app.cfg["agy"]["enabled"] = json!(false);
    rt.update(
        &mut app,
        Update::Collected(
            Feed::Limits,
            started,
            Box::new(Update::Limits(usage(), 1_800_000_000)),
        ),
    );
    assert!(app.data.llms.is_empty());
    assert!(rt.pending.is_empty());
}

#[test]
fn login_toasts_keep_their_text() {
    use super::executor::login_toast;
    use crate::features::usage::ProviderId;
    assert_eq!(
        login_toast(ProviderId::AGY, true),
        (
            "AGY".to_string(),
            vec![
                "터미널에서 로그인".to_string(),
                "끝나면 agy 종료".to_string()
            ]
        )
    );
    assert_eq!(
        login_toast(ProviderId::AGY, false),
        ("AGY".to_string(), vec!["터미널을 못 열었어요".to_string()])
    );
    // 영어 화면은 이 문장을 그대로 번역 표에서 찾는다.
    let mut tiles = crate::deck::Tiles::new();
    let mut wide = crate::deck::Wide::message("AGY", &login_toast(ProviderId::AGY, true).1);
    crate::locale::render(&mut tiles, &mut wide, true);
    let lines: Vec<_> = wide.0.iter().map(|w| w.0.as_str()).collect();
    assert_eq!(lines, ["AGY", "Log in in Terminal", "then quit agy"]);
}

#[test]
fn late_market_updates_match_only_enabled_views_with_the_same_parameters() {
    use crate::{app::Page, features::market::Snapshot};
    let (_dir, mut rt, mut app) =
        rig(json!({"ui_lang":"ko","market":{"enabled":true,"views":["portfolio","sectors"]}}));
    app.go(Page::Stocks);
    let old = app.cfg.clone();
    app.cfg["market"]["views"] = json!(["sectors", "portfolio"]);
    rt.reload_config(&mut app, &old).unwrap();
    let result = |v| {
        Update::Collected(
            Feed::Market(v),
            old.clone(),
            Box::new(Update::Market(
                v,
                Snapshot {
                    breadth: (1, 2),
                    ..Default::default()
                },
            )),
        )
    };
    rt.pending.insert(Feed::Market(4));
    rt.update(&mut app, result(4));
    assert_eq!(app.nav().view, 3);
    assert_eq!(app.data.market[4].breadth, (1, 2));
    let previous = app.cfg.clone();
    app.cfg["market"]["views"] = json!(["sectors"]);
    app.cfg["market"]["sectors"] = json!(["은행"]);
    rt.reload_config(&mut app, &previous).unwrap();
    for view in [3, 4] {
        rt.pending.insert(Feed::Market(view));
        rt.update(&mut app, result(view));
        assert_eq!(app.data.market[view].breadth, (0, 0));
    }
    rt.refresh(&app, Feed::Market(3));
    assert_eq!(app.nav().view, 4);
    assert!(rt.pending.is_empty());
}

#[test]
fn wide_gif_loads_in_the_background_and_reloads_after_an_upload() {
    use image::{codecs::gif::GifEncoder, Delay, Frame, Rgba, RgbaImage};
    let (dir, mut rt, mut app) = rig(json!({"profiles":{"active":"A","items":[
        {"id":"A","clock_style":"gif","wide_gif":"wide.gif"}
    ]}}));
    let wait = |rt: &mut Runtime, app: &mut App, state: &str| {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            rt.media.sync(app);
            if app.data.wide_gif.as_ref().map(|l| l.state()) == Some(state) {
                return;
            }
            assert!(Instant::now() < deadline, "never {state}");
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    // No file yet: the deck shows the clock.
    wait(&mut rt, &mut app, "missing");
    assert!(app.wide_gif().is_none());

    let mut gif = Vec::new();
    GifEncoder::new(&mut gif)
        .encode_frames((0..2u8).map(|i| {
            let image = RgbaImage::from_pixel(16, 16, Rgba([i * 90, 40, 40, 255]));
            Frame::from_parts(image, 0, 0, Delay::from_numer_denom_ms(100, 1))
        }))
        .unwrap();
    let file = dir.path().join("media/A/wide.gif");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, &gif).unwrap();
    // The same key is not reloaded on its own...
    for _ in 0..5 {
        rt.media.sync(&mut app);
    }
    assert_eq!(app.data.wide_gif.as_ref().unwrap().state(), "missing");
    // ...but a copy or upload through the dashboard counts as a change.
    rt.dashboard.live.media.replaced("A");
    wait(&mut rt, &mut app, "ok");
    assert_eq!(app.wide_gif().unwrap().len(), 2);
    // Another profile's files changing does not reload (and restart) this one.
    let playing = app.wide_gif().unwrap().clone();
    rt.dashboard.live.media.replaced("B");
    for _ in 0..5 {
        rt.media.sync(&mut app);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(std::sync::Arc::ptr_eq(app.wide_gif().unwrap(), &playing));

    // Another face frees the frames.
    app.cfg["profiles"]["items"][0]["clock_style"] = json!("classic");
    assert!(rt.media.sync(&mut app));
    assert!(app.data.wide_gif.is_none());
}
