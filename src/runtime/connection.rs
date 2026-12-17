//! 기기 연결, 연결 실패와 재연결

use super::Runtime;
use crate::app::App;
use crate::deck::Device;
use crate::system::{controls, controls::LEVELS, screen};
use anyhow::Result;
use std::time::{Duration, Instant};

/// 연결이 끊긴 뒤 다시 시도하는 간격
const RETRY: Duration = Duration::from_secs(2);

pub struct Connection {
    pub(crate) input: Device,
    pub(crate) output: screen::Output,
}

/// 기기를 열고 모델을 확인한 뒤 홈에서 시작한다.
pub fn connect(app: &mut App) -> Result<(Connection, String)> {
    let (input, writer) = Device::open_pair(&app.cfg)?;
    let product = input.product();
    app.set_extra_inputs(controls::model(&product, &app.cfg));
    let output = screen::Output::start(writer, LEVELS[app.bright_idx()])?;
    app.reset_home();
    Ok((Connection { input, output }, product))
}

/// 연결 상태와 재시도 일정
pub(super) struct Link {
    pub(super) product: String,
    pub(super) retry: Instant,
    last_error: Option<String>,
}

impl Link {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            product: String::new(),
            retry: now,
            last_error: None,
        }
    }

    /// 끊긴 상태에서 재시도 시각이 지났으면 연결한다. 새로 연결되면 `true`.
    /// 연결되면 초기 갱신을 요청하고 상태를 게시한다.
    pub(super) fn ensure(&mut self, rt: &mut Runtime, app: &mut App, now: Instant) -> Result<bool> {
        if rt.deck.is_some() || now < self.retry {
            return Ok(false);
        }
        self.retry = now + RETRY;
        match connect(app) {
            Ok((deck, name)) => {
                rt.deck = Some(deck);
                self.product = name;
                self.last_error = None;
                for intent in app.refreshes() {
                    rt.apply(app, intent)?;
                }
                rt.dashboard.publish(app, &self.product, true);
                Ok(true)
            }
            Err(err) => {
                let message = format!("{err:#}");
                if self.last_error.as_ref() != Some(&message) {
                    eprintln!("{message}");
                    self.last_error = Some(message);
                }
                Ok(false)
            }
        }
    }

    /// 눌림 상태와 웹 화면 캐시를 지우고 재연결을 예약한다.
    pub(super) fn disconnect(
        &mut self,
        rt: &mut Runtime,
        app: &mut App,
        err: anyhow::Error,
        now: Instant,
    ) {
        eprintln!("warning: deck disconnected: {err:#}");
        rt.deck = None;
        app.release_presses();
        rt.dashboard.screen.clear();
        self.retry = now + RETRY;
    }
}
