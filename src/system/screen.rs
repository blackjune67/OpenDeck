//! Native screen capture and image preparation.

mod cache;
mod clock;
mod gif;
mod pacing;
mod scheduler;
mod trace;
mod writer;

use cache::KeyCache;
use trace::Trace;
use writer::write;

use crate::{
    app::{App, Page, View},
    deck::{Device, Icons, Renderer, Tiles, TransferTime, Wide},
    presentation,
};
use anyhow::{bail, Result};
use pacing::{Pacing, Rate, Transfer};
use std::{
    sync::{
        mpsc::{self, Receiver, SyncSender, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const FRAME_GAP: Duration = Duration::from_millis(160);
// Small clock updates are paced by the wall clock. Still leave the device
// breathing room if a transfer finishes late.
const WIDE_GAP: Duration = Duration::from_millis(16);
const KEEPALIVE: Duration = Duration::from_secs(5);
const RECOVERY: Duration = Duration::from_millis(350);

#[derive(Clone, PartialEq)]
pub struct Frame {
    pub page: Page,
    /// 이 프레임을 만들 때의 위치. 전송이 끝난 뒤의 탐색 상태가 아니다.
    pub view: Option<View>,
    pub en: bool,
    tiles: Arc<Tiles>,
    // Stable throughout a minute, shared by the device's animation frames.
    clock_preview: Option<Arc<Wide>>,
    wide: Wide,
}

impl Frame {
    fn new(app: &App, now: chrono::DateTime<chrono::Utc>) -> Self {
        let presentation::Composed { tiles, wide } = presentation::compose(app, now);
        let clock_preview = clock::preview(app, now);
        Self {
            page: app.nav().page,
            view: app.view().cloned(),
            en: app.en(),
            tiles: Arc::new(tiles),
            clock_preview,
            wide,
        }
    }

    /// The tiles sent to the device: key assignments drawn over the base screen.
    pub fn tiles(&self) -> &Tiles {
        &self.tiles
    }

    /// The wide key's picture as sent to the device.
    pub fn wide(&self) -> &Wide {
        &self.wide
    }

    fn same_target(&self, other: &Self) -> bool {
        self.page == other.page && self.view == other.view
    }

    fn only_clock_changed(&self, previous: &Self) -> bool {
        self.clock_preview.is_some()
            && self.clock_preview == previous.clock_preview
            && self.same_target(previous)
            && self.en == previous.en
            && self.tiles == previous.tiles
            && self.wide != previous.wide
    }
}

enum Command {
    Screen(Arc<Frame>, Option<Trace>),
    Wide(Arc<Frame>),
    Clock,
    Brightness(u8),
}

pub struct Sent {
    pub frame: Arc<Frame>,
    pub icons: Icons,
    pub preview: Option<Vec<u8>>,
    pub trace_id: Option<u64>,
}

type Completion = Result<(Done, TransferTime)>;

enum Done {
    Screen(Sent),
    Animation(Arc<Frame>),
    Clock,
    Brightness(u8),
}

// Only poll() dispatches commands, and only after the previous one returned.
// While the writer is busy the main loop replaces wanted without queueing work.
pub struct Output {
    tx: SyncSender<Command>,
    rx: Receiver<Completion>,
    busy: bool,
    writing_wide: bool,
    partial_enabled: bool,
    pacing: Pacing,
    clock: clock::Policy,
    wanted: Option<Arc<Frame>>,
    sent: Option<Arc<Frame>>,
    brightness: u8,
    applied: Option<u8>,
    next_frame: Instant,
    clock_due: Instant,
    /// The GIF frame (animation id, index) whose delay `gif_due` counts, and when it ends.
    gif_timer: Option<(u64, usize)>,
    gif_due: Instant,
    failures: u8,
    probe_at: Option<Instant>,
    trace: Option<Trace>,
    frame_id: u64,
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
                let mut cache = KeyCache::default();
                while let Ok(command) = commands.recv() {
                    if results
                        .send(write(&device, &renderer, &mut cache, command))
                        .is_err()
                    {
                        return;
                    }
                }
            })?;
        output.dispatch(Command::Brightness(brightness))?;
        Ok(output)
    }

    fn channels(brightness: u8) -> (Self, Receiver<Command>, mpsc::Sender<Completion>) {
        let (tx, commands) = mpsc::sync_channel(1);
        let (results, rx) = mpsc::channel();
        let now = Instant::now();
        (
            Self {
                tx,
                rx,
                busy: false,
                writing_wide: false,
                partial_enabled: true,
                pacing: Pacing::default(),
                clock: clock::Policy::default(),
                wanted: None,
                sent: None,
                brightness,
                applied: None,
                next_frame: now,
                clock_due: now,
                gif_timer: None,
                gif_due: now,
                failures: 0,
                probe_at: None,
                trace: None,
                frame_id: 0,
            },
            commands,
            results,
        )
    }

    pub fn brightness(&mut self, level: u8) {
        self.brightness = level;
    }

    pub fn update(&mut self, app: &App, now: chrono::DateTime<chrono::Utc>) {
        self.clock.held = app.wide_pressed();
        let mut frame = Frame::new(app, now);
        if !self.partial_enabled {
            frame.use_minute_preview();
        } else if frame.clock_preview.is_some()
            && self
                .sent
                .as_ref()
                .is_some_and(|sent| !frame.same_target(sent))
        {
            frame.wide.finish_folds();
        } else if let Some(playing) = self.playing_gif(&frame) {
            // A redraw of the same place keeps the GIF where it is instead of restarting it.
            frame.wide = playing;
        }
        if self.wanted.as_deref() != Some(&frame) {
            if self
                .wanted
                .as_ref()
                .is_none_or(|prev| prev.view != frame.view)
            {
                if let Some(skipped) = self.trace.take() {
                    eprintln!("deck-skip frame={} reason=superseded", skipped.id);
                }
            }
            self.wanted = Some(Arc::new(frame));
        }
    }

    pub fn trace_frame(&mut self, origin: Option<Instant>) {
        if origin.is_none() || self.sent == self.wanted || self.animation_pending() {
            self.trace = None;
            return;
        }
        if self.trace.is_some() {
            return;
        }
        self.trace = origin.map(|origin| {
            self.frame_id += 1;
            let ready = Instant::now();
            let wait = if self.probe_at.is_some() {
                "recovery"
            } else if self.busy {
                "writer"
            } else if self.next_frame > ready {
                "frame-gap"
            } else {
                "ready"
            };
            Trace {
                origin,
                ready,
                id: self.frame_id,
                wait,
            }
        });
    }

    fn dispatch(&mut self, cmd: Command) -> Result<()> {
        debug_assert!(!self.busy);
        self.writing_wide = matches!(cmd, Command::Wide(_));
        if self.tx.try_send(cmd).is_err() {
            bail!("deck writer unavailable");
        }
        self.busy = true;
        Ok(())
    }

    fn finish(&mut self, done: Done, timing: TransferTime, now: Instant) -> Option<Sent> {
        let mut completed = None;
        let mut timing = timing;
        let kind = match done {
            Done::Animation(frame) => {
                // A GIF frame takes longer the larger it is. Judge only the delay beyond that.
                if let Some(picture) = frame.wide.picture_frame() {
                    timing.elapsed = timing.elapsed.saturating_sub(gif::size_allowance(picture));
                }
                self.next_frame = now + WIDE_GAP;
                self.sent = Some(frame);
                self.failures = 0;
                Transfer::Wide
            }
            Done::Screen(sent) => {
                self.next_frame = now + FRAME_GAP;
                self.failures = 0;
                // An obsolete completion must not extend the next view's pause.
                if self
                    .sent
                    .as_ref()
                    .is_some_and(|old| !old.same_target(&sent.frame))
                    && self
                        .wanted
                        .as_ref()
                        .is_some_and(|target| target.same_target(&sent.frame))
                {
                    self.clock.arrived(now);
                }
                self.sent = Some(sent.frame.clone());
                completed = Some(sent);
                Transfer::Other
            }
            Done::Clock => {
                self.clock_due = now + KEEPALIVE;
                if self.probe_at.take().is_some() {
                    self.next_frame = now + FRAME_GAP;
                }
                Transfer::Keepalive
            }
            Done::Brightness(level) => {
                self.applied = Some(level);
                Transfer::Other
            }
        };
        let paused = self.pacing.rate == Rate::Paused;
        self.pacing.observe(kind, timing);
        // Probe once on entering a stall. Subsequent successful navigation
        // must not start another probe ahead of the next scheduled keepalive.
        if !paused && kind != Transfer::Keepalive && self.pacing.waiting_for_probe() {
            self.clock_due = now;
        }
        // Drop ticks queued during a stall, preserving pending view or minute changes.
        if (paused || !self.clock_allowed(now)) && self.animation_pending() {
            self.wanted = self.sent.clone();
        }
        completed
    }

    fn animation_pending(&self) -> bool {
        self.wanted
            .as_ref()
            .zip(self.sent.as_ref())
            .is_some_and(|(wanted, sent)| wanted.only_clock_changed(sent))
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
            let wide = std::mem::take(&mut self.writing_wide);
            match result {
                Ok((done, timing)) => completed = self.finish(done, timing, now),
                Err(error) => {
                    self.pacing.failed();
                    if wide {
                        // Probe before resending a complete page, and keep using
                        // the conservative full-frame path until reconnect.
                        self.partial_enabled = false;
                        if let Some(frame) = &mut self.wanted {
                            Arc::make_mut(frame).use_minute_preview();
                        }
                    }
                    let transient = matches!(error.downcast_ref::<hidapi::HidError>(),
                        Some(hidapi::HidError::HidApiError { message })
                        if message.contains("0xE00002BC"));
                    if (!transient && !wide) || self.failures >= 3 {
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
mod tests;

#[cfg(test)]
mod round_trip;
