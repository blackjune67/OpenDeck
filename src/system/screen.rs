//! Native screen capture and image preparation.

use crate::{
    app::{App, Page},
    deck::{self, Device, Icons, Renderer, Tiles, Wide},
    presentation,
};
use anyhow::{bail, Context, Result};
use std::{
    sync::{
        mpsc::{self, Receiver, SyncSender, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const FRAME_GAP: Duration = Duration::from_millis(160);
const KEEPALIVE: Duration = Duration::from_secs(5);
const RECOVERY: Duration = Duration::from_millis(350);

#[derive(PartialEq)]
pub struct Frame {
    pub page: Page,
    pub en: bool,
    pub original: Tiles,
    tiles: Tiles,
    wide: Wide,
}

impl Frame {
    fn new(app: &App, now: i64, blink: bool) -> Self {
        let presentation::Composed {
            original,
            tiles,
            wide,
        } = presentation::compose(app, now, blink);
        Self {
            page: app.nav().page,
            en: app.en(),
            original,
            tiles,
            wide,
        }
    }
}

enum Command {
    Screen(Arc<Frame>),
    Clock,
    Brightness(u8),
}

pub struct Sent {
    pub frame: Arc<Frame>,
    pub icons: Icons,
}

enum Done {
    Screen(Sent),
    Clock,
    Brightness(u8),
}

fn write(device: &Device, renderer: &Renderer, command: Command) -> Result<Done> {
    match command {
        Command::Screen(frame) => {
            let icons = renderer.icons(&frame.tiles, &frame.wide)?;
            let bytes = deck::bundle_icons(&icons)?;
            device
                .send(1, &bytes)
                .with_context(|| format!("page={} bytes={}", frame.page.id(), bytes.len()))?;
            Ok(Done::Screen(Sent { frame, icons }))
        }
        Command::Clock => {
            device.keepalive()?;
            Ok(Done::Clock)
        }
        Command::Brightness(level) => {
            device.brightness(level)?;
            Ok(Done::Brightness(level))
        }
    }
}

// Only poll() dispatches commands, and only after the previous one returned.
// While the writer is busy the main loop replaces wanted without queueing work.
pub struct Output {
    tx: SyncSender<Command>,
    rx: Receiver<Result<Done>>,
    busy: bool,
    wanted: Option<Arc<Frame>>,
    sent: Option<Arc<Frame>>,
    brightness: u8,
    applied: Option<u8>,
    next_frame: Instant,
    clock_due: Instant,
    failures: u8,
    probe_at: Option<Instant>,
}

impl Output {
    pub fn start(device: Device, brightness: u8) -> Result<Self> {
        let (mut output, commands, results) = Self::channels(brightness);
        thread::Builder::new()
            .name("deck-output".into())
            .spawn(move || {
                let renderer = match Renderer::new() {
                    Ok(renderer) => renderer,
                    Err(err) => {
                        let _ = results.send(Err(err));
                        return;
                    }
                };
                while let Ok(command) = commands.recv() {
                    if results.send(write(&device, &renderer, command)).is_err() {
                        return;
                    }
                }
            })?;
        output.dispatch(Command::Brightness(brightness))?;
        Ok(output)
    }

    fn channels(brightness: u8) -> (Self, Receiver<Command>, mpsc::Sender<Result<Done>>) {
        let (tx, commands) = mpsc::sync_channel(1);
        let (results, rx) = mpsc::channel();
        let now = Instant::now();
        (
            Self {
                tx,
                rx,
                busy: false,
                wanted: None,
                sent: None,
                brightness,
                applied: None,
                next_frame: now,
                clock_due: now,
                failures: 0,
                probe_at: None,
            },
            commands,
            results,
        )
    }

    pub fn brightness(&mut self, level: u8) {
        self.brightness = level;
    }

    pub fn update(&mut self, app: &App, now: i64, blink: bool) {
        let frame = Frame::new(app, now, blink);
        if self.wanted.as_deref() != Some(&frame) {
            self.wanted = Some(Arc::new(frame));
        }
    }

    fn dispatch(&mut self, cmd: Command) -> Result<()> {
        debug_assert!(!self.busy);
        if self.tx.try_send(cmd).is_err() {
            bail!("deck writer unavailable");
        }
        self.busy = true;
        Ok(())
    }

    fn schedule(&mut self, now: Instant) -> Result<()> {
        if let Some(at) = self.probe_at {
            if now >= at {
                self.dispatch(Command::Clock)?;
            }
        } else if self.applied != Some(self.brightness) {
            self.dispatch(Command::Brightness(self.brightness))?;
        } else if now >= self.clock_due {
            self.dispatch(Command::Clock)?;
        } else if now >= self.next_frame && self.sent != self.wanted {
            if let Some(frame) = &self.wanted {
                self.dispatch(Command::Screen(frame.clone()))?;
            }
        }
        Ok(())
    }

    pub fn poll(&mut self, now: Instant) -> Result<Option<Sent>> {
        let mut completed = None;
        if self.busy {
            let result = match self.rx.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => bail!("deck writer stopped"),
            };
            self.busy = false;
            match result {
                Ok(Done::Screen(sent)) => {
                    self.next_frame = now + FRAME_GAP;
                    self.sent = Some(sent.frame.clone());
                    self.failures = 0;
                    completed = Some(sent);
                }
                Ok(Done::Clock) => {
                    self.clock_due = now + KEEPALIVE;
                    if self.probe_at.take().is_some() {
                        self.next_frame = now + FRAME_GAP;
                    }
                }
                Ok(Done::Brightness(level)) => self.applied = Some(level),
                Err(error) => {
                    let transient = matches!(error.downcast_ref::<hidapi::HidError>(),
                        Some(hidapi::HidError::HidApiError { message })
                        if message.contains("0xE00002BC"));
                    if !transient || self.failures >= 3 {
                        return Err(error);
                    }
                    self.failures += 1;
                    let delay = RECOVERY * u32::from(self.failures);
                    eprintln!("warning: deck write failed: {error:#}; probing in {delay:?}");
                    self.probe_at = Some(now + delay);
                    // The firmware may have consumed part of the previous frame.
                    // Even a return to the last successful page needs a redraw.
                    self.sent = None;
                }
            }
        }
        self.schedule(now)?;
        Ok(completed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::Event;
    use serde_json::json;

    fn ready() -> (Output, Receiver<Command>, mpsc::Sender<Result<Done>>) {
        let (mut out, commands, results) = Output::channels(80);
        out.applied = Some(80);
        out.clock_due = Instant::now() + KEEPALIVE;
        (out, commands, results)
    }

    fn screen(commands: &Receiver<Command>, page: u8) -> Done {
        let Command::Screen(frame) = commands.try_recv().unwrap() else {
            panic!("expected screen")
        };
        assert_eq!(frame.page.id(), page);
        Done::Screen(Sent {
            frame,
            icons: Icons::new(),
        })
    }

    fn fail() -> anyhow::Error {
        hidapi::HidError::HidApiError {
            message: "IOHIDDeviceSetReport failed: (0xE00002BC)".into(),
        }
        .into()
    }

    #[test]
    fn blocked_writer_keeps_only_latest_home_and_serializes_controls() {
        let (mut out, commands, results) = ready();
        let mut app = App::new(json!({"ui_lang":"ko"}));
        let now = Instant::now();
        let mut at = now;
        let time = 1700000000;
        app.go(Page::Summary);
        out.update(&app, time, false);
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
            out.update(&app, time, false);
            out.brightness(50);
            assert!(out.poll(at).unwrap().is_none());
            assert!(commands.try_recv().is_err());
        }
        results.send(Ok(first)).unwrap();
        assert_eq!(out.poll(at).unwrap().unwrap().frame.page, Page::Summary);
        assert!(matches!(commands.try_recv(), Ok(Command::Brightness(50))));
        results.send(Ok(Done::Brightness(50))).unwrap();
        out.poll(at).unwrap();
        assert!(matches!(commands.try_recv(), Ok(Command::Clock)));
        results.send(Ok(Done::Clock)).unwrap();
        at += FRAME_GAP;
        out.poll(at).unwrap();
        results.send(Ok(screen(&commands, 0))).unwrap();
        let home = out.poll(at).unwrap().unwrap().frame;
        assert_eq!(
            [0, 1, 2, 3, 5].map(|i| home.tiles[&i].title.as_str()),
            ["요약", "", "작업 현황", "머신", "주식"]
        );
        out.poll(at + FRAME_GAP).unwrap();
        assert!(commands.try_recv().is_err());
    }

    #[test]
    fn failure_probes_before_redrawing_even_if_home_was_previously_sent() {
        let (mut out, commands, results) = ready();
        let mut app = App::new(json!({}));
        let mut at = Instant::now();
        out.update(&app, 0, false);
        out.poll(at).unwrap();
        results.send(Ok(screen(&commands, 0))).unwrap();
        out.poll(at).unwrap();
        at += FRAME_GAP;
        app.go(Page::Agents);
        out.update(&app, 0, false);
        out.poll(at).unwrap();
        screen(&commands, 3);
        results.send(Err(fail())).unwrap();
        assert!(out.poll(at).unwrap().is_none());
        app.go(Page::Home);
        out.update(&app, 0, false);
        out.poll(at + FRAME_GAP).unwrap();
        assert!(commands.try_recv().is_err());
        at += RECOVERY;
        out.poll(at).unwrap();
        assert!(matches!(commands.try_recv(), Ok(Command::Clock)));
        results.send(Ok(Done::Clock)).unwrap();
        out.poll(at).unwrap();
        assert!(commands.try_recv().is_err());
        out.poll(at + FRAME_GAP).unwrap();
        screen(&commands, 0);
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
        let (mut deck, _) = crate::runtime::connect(&mut app)?;
        let start = Instant::now();
        let mut slowest = Duration::ZERO;
        let mut failures = 0;
        for n in 0..=300 {
            app.go(Page::ALL[n % 6]);
            deck.output.update(&app, crate::util::now(), false);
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
        for (index, action, page) in [
            (12, 1, 1),
            (12, 1, 1),
            (10, 1, 6),
            (12, 0, 6),
            (10, 0, 6),
            (12, 1, 1),
            (12, 0, 1),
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
}
