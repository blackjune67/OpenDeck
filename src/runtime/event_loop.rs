//! 기기 이벤트 루프. 한 바퀴의 순서만 담는다:
//! 연결 확인 → 웹 요청과 설정 반영 → 기기 입력 → 작업 결과 반영 →
//! 예약 갱신과 화면 전송 → 오류 복구 → 상태 게시와 응답

use super::config_sync::Request;
use super::connection::Link;
use super::scheduler::{Redraw, Schedule};
use super::Runtime;
use crate::app::{App, Intent, Page};
use crate::dashboard;
use crate::system::{controls, screen};
use anyhow::Result;
use serde_json::Value;
use std::{
    path::PathBuf,
    sync::mpsc::{self, channel, Receiver},
    time::{Duration, Instant},
};

/// 웹 요청 큐 용량
const REQUEST_QUEUE: usize = 256;
/// 한 바퀴에 처리하는 웹 요청 수
const REQUEST_BATCH: usize = 64;
/// 웹 요청이 루프의 응답을 기다리는 시간
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
/// 기기가 없을 때 웹 요청을 기다리는 시간
const IDLE_WAIT: Duration = Duration::from_millis(40);

pub fn run(mut app: App, home: PathBuf, config: PathBuf) -> Result<()> {
    let media = crate::integrations::wide_gif::store::root(&home);
    let dashboard = dashboard::Dashboard::new(config, media, &mut app.cfg);
    let (requests, incoming) = mpsc::sync_channel(REQUEST_QUEUE);
    dashboard.publish(&mut app, false);
    let web = dashboard::web::start(&app.cfg, dashboard.live.clone(), move |request| {
        let (reply, response) = channel();
        if requests.try_send((request, reply)).is_err() {
            return dashboard::Reply::unavailable();
        }
        response
            .recv_timeout(REPLY_TIMEOUT)
            .unwrap_or_else(|_| dashboard::Reply::unavailable())
    });
    // The menu bar opens only its own dashboard. Exit before taking the
    // device if another instance already owns the requested web port.
    if web.is_none()
        && app.cfg["dashboard_web"]["enabled"] != false
        && std::env::var_os("OPENDECK_REQUIRE_DASHBOARD").as_deref() == Some("1".as_ref())
    {
        anyhow::bail!("OpenDeck dashboard failed to start");
    }
    let mut rt = Runtime::new(home, dashboard);
    let start = Instant::now();
    let mut link = Link::new(start);
    let mut schedule = Schedule::new(start);
    let mut redraw = Redraw::new();
    let mut dirty = true;
    let mut previous_read = start;

    loop {
        dirty |= link.ensure(&mut rt, &mut app, Instant::now())?;

        let requests = take_requests(&incoming, rt.deck.is_some());
        let count = requests.len();
        let web_start = Instant::now();
        let mut replies = Vec::new();
        let mut device_error = None;
        if schedule.config_due(Instant::now(), !requests.is_empty()) {
            let synced = rt.sync_config(&mut app, requests);
            replies = synced.replies;
            device_error = synced.device_error;
            dirty |= synced.dirty;
        }

        app.set_extra_inputs(controls::has_extra_inputs(&app.cfg));
        if device_error.is_none() {
            let now = Instant::now();
            let gap = now.duration_since(previous_read);
            previous_read = now;
            if debug(&app.cfg) && (count > 0 || gap > Duration::from_millis(50)) {
                eprintln!(
                    "deck-loop requests={count} web_us={} read_gap_us={}",
                    now.duration_since(web_start).as_micros(),
                    gap.as_micros()
                );
            }
            device_error = rt.read_input(&mut app, start, &mut dirty);
        }

        while let Ok(update) = rt.recv.try_recv() {
            rt.update(&mut app, update);
            dirty = true;
        }
        dirty |= rt.media.sync(&mut app);

        if rt.deck.is_some() && device_error.is_none() {
            let manual: Vec<_> = app
                .refreshes()
                .into_iter()
                .filter_map(|intent| match intent {
                    Intent::Refresh(feed) => Some(feed),
                    _ => None,
                })
                .collect();
            for feed in schedule.due(Instant::now(), app.nav().page, &manual) {
                rt.refresh(&app, feed);
            }
            device_error = rt.draw(&mut app, start, &mut redraw, &mut dirty);
        }

        if let Some(err) = device_error {
            link.disconnect(&mut rt, &mut app, err, Instant::now());
        }
        rt.dashboard.publish(&mut app, rt.deck.is_some());
        for (sender, result) in replies {
            let _ = sender.send(result);
        }
    }
}

/// 쌓인 웹 요청을 한 바퀴에 모두 가져온다. 한 바퀴에 하나씩이면 기기 읽기와
/// 화면 그리기 사이에 요청이 밀려 브라우저가 503 을 받는다 (아이콘 14장 + 설정 + 덱 정보).
fn take_requests(incoming: &Receiver<Request>, connected: bool) -> Vec<Request> {
    let mut requests = Vec::new();
    if !connected {
        match incoming.recv_timeout(IDLE_WAIT) {
            Ok(request) => requests.push(request),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => std::thread::sleep(IDLE_WAIT),
        }
    }
    while requests.len() < REQUEST_BATCH {
        match incoming.try_recv() {
            Ok(request) => requests.push(request),
            Err(_) => break,
        }
    }
    requests
}

fn debug(cfg: &Value) -> bool {
    cfg["debug_input"] == true || cfg["log_level"] == "DEBUG"
}

impl Runtime {
    /// 기기 입력을 상태 전이와 의도 실행으로 넘긴다. 기기 오류를 돌려준다.
    fn read_input(
        &mut self,
        app: &mut App,
        start: Instant,
        dirty: &mut bool,
    ) -> Option<anyhow::Error> {
        let events = match self.deck.as_ref()?.input.events() {
            Ok(events) => events,
            Err(err) => return Some(err),
        };
        let mut device_error = None;
        for e in events {
            if device_error.is_some() {
                break;
            }
            let input = Instant::now();
            let previous = debug(&app.cfg).then(|| app.view().cloned());
            let extra = controls::has_extra_inputs(&app.cfg);
            if debug(&app.cfg) {
                let slot = controls::decode(e, extra, &app.cfg);
                eprintln!(
                    "input t={}ms index={} action={} slot={}",
                    start.elapsed().as_millis(),
                    e.index,
                    e.action,
                    slot.as_ref().map_or("unmapped", |s| &s.key)
                );
            }
            for intent in app.handle(e, extra) {
                if let Err(err) = self.apply(app, intent) {
                    device_error = Some(err);
                    break;
                }
            }
            // Preserve each location change, but publish only once after draw
            // has handed the latest screen to the device output scheduler.
            self.dashboard.sync_view(app, true);
            if let (Some(previous), Some(view)) = (previous, app.view()) {
                if previous.as_ref() != Some(view) {
                    eprintln!(
                        "deck-input view={} t0_us={} key={} action={}",
                        view.view_id,
                        input.duration_since(start).as_micros(),
                        e.index,
                        e.action
                    );
                }
            }
            *dirty = true;
        }
        device_error
    }

    /// 다시 그릴 때가 되면 화면을 맡기고, 전송이 끝난 화면을 웹에 게시한다. 기기 오류를 돌려준다.
    fn draw(
        &mut self,
        app: &mut App,
        start: Instant,
        redraw: &mut Redraw,
        dirty: &mut bool,
    ) -> Option<anyhow::Error> {
        let wall = chrono::Utc::now();
        let now = wall.timestamp();
        let tick = Redraw::tick(start.elapsed());
        let page = app.nav().page;
        // Recheck visible app bundles even without a press or a settings change.
        *dirty |= redraw.due(tick, now / 60, || {
            page == Page::Home && app.shortcuts().iter().any(|key| key["type"] == "app")
        });
        if app.expire_toast() {
            *dirty = true;
        }
        self.dashboard.sync_view(app, true);
        let output = &mut self.deck.as_mut()?.output;
        let clock_due = redraw.clock_due(wall);
        if *dirty {
            output.update(app, wall);
            output.trace_frame(debug(&app.cfg).then_some(start));
            *dirty = false;
            redraw.drawn(tick, now / 60);
        } else if clock_due || output.gif_frame_due(Instant::now()) {
            output.animate_clock(app, wall, Instant::now());
        }
        match output.poll(Instant::now()) {
            Ok(Some(screen::Sent {
                frame,
                mut icons,
                preview,
                trace_id,
            })) => {
                if let Some(still) = preview {
                    icons.insert(13, still);
                }
                let rev = self.dashboard.screen.publish(
                    frame.page,
                    frame.view.as_ref(),
                    frame.en,
                    frame.tiles(),
                    frame.wide(),
                    icons,
                );
                self.dashboard.live.screen_changed();
                if debug(&app.cfg) {
                    let view = frame.view.as_ref().map_or("-", |v| v.view_id.as_str());
                    eprintln!(
                        "deck-publish view={view} frame={} rev={rev} t5_us={} t5_unix_ms={}",
                        trace_id.unwrap_or_default(),
                        start.elapsed().as_micros(),
                        chrono::Utc::now().timestamp_millis()
                    );
                }
                None
            }
            Ok(None) => None,
            Err(err) => Some(err),
        }
    }
}
