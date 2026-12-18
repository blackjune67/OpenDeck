//! Native screen capture and image preparation.

mod pacing;
mod trace;
use trace::Trace;

use crate::{
    app::{App, Page, View},
    deck::{self, Device, Icons, Renderer, Tiles, TransferTime, Wide},
    presentation,
};
use anyhow::{bail, Context, Result};
use pacing::{Pacing, Rate, Transfer};
use std::{
    collections::VecDeque,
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
    // Leave the writer free for Up while browsing launcher folders. A feature
    // opened from a folder retains its path but has its own wide-key behavior.
    fn in_folder(app: &App) -> bool {
        app.nav().page == Page::Home && !app.nav().folder_path.is_empty()
    }

    fn new(app: &App, now: chrono::DateTime<chrono::Utc>) -> Self {
        let presentation::Composed { tiles, mut wide } = presentation::compose(app, now);
        let clock_preview = app.clock_visible().then(|| {
            // A settled clock at the start of the minute.
            let minute =
                chrono::DateTime::from_timestamp(now.timestamp().div_euclid(60) * 60, 999_999_999)
                    .unwrap_or(now);
            let mut still = presentation::clock::face(app, minute);
            crate::locale::render(&mut Tiles::new(), &mut still, app.en());
            if Self::in_folder(app) {
                wide = still.clone();
            }
            Arc::new(still)
        });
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

    fn only_clock_changed(&self, previous: &Self) -> bool {
        self.clock_preview.is_some()
            && self.clock_preview == previous.clock_preview
            && self.page == previous.page
            && self.view == previous.view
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

/// Keep the two most recent layouts so Up can reuse the parent's key images.
/// Always redraw the wide key and send the complete manifest on navigation.
#[derive(Default)]
struct KeyCache(VecDeque<(Arc<Tiles>, Icons)>);

impl KeyCache {
    fn render(&mut self, renderer: &Renderer, frame: &Frame) -> Result<Icons> {
        if let Some(index) = self.0.iter().position(|(tiles, _)| *tiles == frame.tiles) {
            self.0.swap(0, index);
            let mut rendered = self.0[0].1.clone();
            rendered.insert(13, renderer.wide(&frame.wide)?);
            return Ok(rendered);
        }
        let icons = renderer.icons(&frame.tiles, &frame.wide)?;
        let mut keys = icons.clone();
        keys.remove(&13);
        self.0.truncate(1);
        self.0.push_front((frame.tiles.clone(), keys));
        Ok(icons)
    }
}

fn write(
    device: &Device,
    renderer: &Renderer,
    cache: &mut KeyCache,
    command: Command,
) -> Completion {
    match command {
        Command::Wide(frame) => {
            let bytes = deck::bundle_wide(&renderer.wide(&frame.wide)?)?;
            let timing = device
                .send(0x000d, &bytes)
                .with_context(|| format!("wide clock bytes={}", bytes.len()))?;
            Ok((Done::Animation(frame), timing))
        }
        Command::Screen(frame, trace) => {
            let received = Instant::now();
            let cached = trace.is_some() && cache.0.iter().any(|(tiles, _)| *tiles == frame.tiles);
            let icons = cache.render(renderer, &frame)?;
            let bytes = deck::bundle_icons(&icons)?;
            let timing = device
                .send(1, &bytes)
                .with_context(|| format!("page={} bytes={}", frame.page.id(), bytes.len()))?;
            if let Some(trace) = trace {
                trace.sent(&frame, received, timing, bytes.len(), cached);
            }
            let preview = frame
                .clock_preview
                .as_deref()
                .filter(|still| *still != &frame.wide)
                .map(|wide| renderer.wide(wide))
                .transpose()?;
            Ok((
                Done::Screen(Sent {
                    frame,
                    icons,
                    preview,
                    trace_id: trace.map(|t| t.id),
                }),
                timing,
            ))
        }
        Command::Clock => Ok((Done::Clock, device.keepalive()?)),
        Command::Brightness(level) => Ok((Done::Brightness(level), device.brightness(level)?)),
    }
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
    wanted: Option<Arc<Frame>>,
    sent: Option<Arc<Frame>>,
    brightness: u8,
    applied: Option<u8>,
    next_frame: Instant,
    clock_due: Instant,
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
                wanted: None,
                sent: None,
                brightness,
                applied: None,
                next_frame: now,
                clock_due: now,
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
        let frame = Frame::new(app, now);
        if self.wanted.as_deref() != Some(&frame) {
            if self
                .wanted
                .as_ref()
                .is_none_or(|prev| prev.view != frame.view)
            {
                self.trace = None;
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

    pub fn animate_clock(&mut self, app: &App, wall: chrono::DateTime<chrono::Utc>) {
        if self.pacing.rate == Rate::Paused || Frame::in_folder(app) {
            return;
        }
        let Some(frame) = &mut self.wanted else {
            return;
        };
        if frame.page != app.nav().page || frame.view.as_ref() != app.view() || !app.clock_visible()
        {
            return;
        }
        let mut wide = presentation::clock::face(app, wall);
        crate::locale::render(&mut Tiles::new(), &mut wide, frame.en);
        if wide != frame.wide {
            Arc::make_mut(frame).wide = wide;
        }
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

    fn schedule(&mut self, now: Instant) -> Result<()> {
        // Folders share Page::Home, so compare the complete view.
        let navigating = self
            .wanted
            .as_ref()
            .zip(self.sent.as_ref())
            .is_some_and(|(wanted, sent)| wanted.page != sent.page || wanted.view != sent.view);
        // A failed write requires recovery. A slow but successful write does
        // not: reserve the next slot for navigation, even during the frame gap.
        if let Some(at) = self.probe_at {
            if now >= at {
                self.dispatch(Command::Clock)?;
            }
        } else if self.applied != Some(self.brightness) {
            self.dispatch(Command::Brightness(self.brightness))?;
        } else if now >= self.clock_due && !navigating {
            self.dispatch(Command::Clock)?;
        } else if now >= self.next_frame && self.sent != self.wanted {
            if let Some(frame) = &self.wanted {
                // A partial manifest must be relative to the last successful
                // transmission, never to an intermediate frame we skipped.
                let animation = self.animation_pending();
                // A dirty redraw can also produce a clock-only frame. Gate both
                // paths, including the full-manifest fallback, at dispatch.
                if !navigating && self.pacing.waiting_for_probe() {
                    return Ok(());
                }
                if animation {
                    if !self.pacing.animation_due(now) {
                        return Ok(());
                    }
                    self.pacing.started_animation(now);
                }
                let command = if animation && self.partial_enabled {
                    Command::Wide(frame.clone())
                } else {
                    Command::Screen(frame.clone(), self.trace.take())
                };
                self.dispatch(command)?;
            }
        }
        Ok(())
    }

    fn finish(&mut self, done: Done, timing: TransferTime, now: Instant) -> Option<Sent> {
        let mut completed = None;
        let kind = match done {
            Done::Animation(frame) => {
                self.next_frame = now + WIDE_GAP;
                self.sent = Some(frame);
                self.failures = 0;
                Transfer::Wide
            }
            Done::Screen(sent) => {
                self.next_frame = now + FRAME_GAP;
                self.failures = 0;
                let previous = self.sent.replace(sent.frame.clone());
                if previous.is_some_and(|prev| sent.frame.only_clock_changed(&prev)) {
                    Transfer::FullAnimation
                } else {
                    completed = Some(sent);
                    Transfer::Other
                }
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
        if (paused || self.pacing.rate == Rate::Paused) && self.animation_pending() {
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
mod tests {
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
            out.animate_clock(&app, second);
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
    fn folder_clock_changes_only_at_rollover_and_does_not_freeze_features_or_home() {
        let wall = chrono::DateTime::UNIX_EPOCH;
        let later = wall + chrono::Duration::milliseconds(12_300);
        for &style in presentation::clock::STYLES {
            let (mut out, _commands, _results) = ready();
            let mut app = App::new(json!({"profiles":{"active":"A","items":[{
                "id":"A", "clock_style":style,
                "home_pages":[[{"name":"Dev","pages":[["summary","up"]]}]]
            }]}}));
            for action in [1, 0] {
                app.handle(
                    Event {
                        index: 0,
                        encoder: false,
                        action,
                    },
                    false,
                );
            }
            assert!(Frame::in_folder(&app) && app.clock_visible());
            out.update(&app, wall);
            let initial = out.wanted.clone().unwrap();
            assert!(initial.clock_preview.as_deref() == Some(initial.wide()));
            out.animate_clock(&app, later);
            assert!(Arc::ptr_eq(&initial, out.wanted.as_ref().unwrap()));
            // Key-down and app rechecks also compose complete frames.
            out.update(&app, later);
            assert!(Arc::ptr_eq(&initial, out.wanted.as_ref().unwrap()));
            out.update(&app, wall + chrono::Duration::minutes(1));
            assert!(out.wanted.as_ref().unwrap().wide != initial.wide);

            for page in [Page::Summary, Page::Home] {
                if page == Page::Home {
                    app.reset_home();
                } else {
                    app.go(page);
                }
                out.update(&app, wall);
                let before = out.wanted.clone().unwrap();
                out.animate_clock(&app, later);
                assert!(
                    out.wanted.as_ref().unwrap().only_clock_changed(&before),
                    "{style}"
                );
            }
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
        assert!(Frame::in_folder(&app));
        cache.render(&renderer, &Frame::new(&app, wall)).unwrap();
        app.reset_home();
        let parent = Frame::new(&app, wall + chrono::Duration::minutes(1));
        let icons = cache.render(&renderer, &parent).unwrap();
        assert!(Arc::ptr_eq(&cache.0[0].0, &home.tiles));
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

        out.animate_clock(&app, wall + chrono::Duration::milliseconds(200));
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
        out.animate_clock(&app, wall + chrono::Duration::milliseconds(267));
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
        out.animate_clock(&app, wall + chrono::Duration::milliseconds(334));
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
        out.animate_clock(&app, wall + chrono::Duration::seconds(1));
        assert!(Arc::ptr_eq(&before, out.wanted.as_ref().unwrap()));
    }

    #[test]
    fn failed_clock_write_probes_then_falls_back_to_full_manifests() {
        let (mut out, commands, results) = ready();
        let app = App::new(json!({"ui_lang":"en"}));
        let wall = chrono::DateTime::UNIX_EPOCH;
        let mut at = Instant::now();
        out.update(&app, wall);
        out.poll(at).unwrap();
        results.send(fast(screen(&commands, 0))).unwrap();
        out.poll(at).unwrap();
        out.animate_clock(&app, wall + chrono::Duration::seconds(1));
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
        for n in 2..=3 {
            at += FRAME_GAP;
            out.animate_clock(&app, wall + chrono::Duration::seconds(n));
            out.poll(at).unwrap();
            results.send(fast(screen(&commands, 0))).unwrap();
            out.poll(at).unwrap();
        }
    }

    #[test]
    fn clock_ticks_do_not_replace_dedicated_views_or_key_bindings() {
        let (mut out, _commands, _results) = ready();
        let mut app = App::new(json!({"profiles":{"active":"A","items":[{"id":"A"}]}}));
        let mut unchanged = |app: &App| {
            out.update(app, chrono::DateTime::UNIX_EPOCH);
            let before = out.wanted.clone().unwrap();
            out.animate_clock(app, chrono::DateTime::from_timestamp(2, 0).unwrap());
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
        assert!(matches!(commands.try_recv(), Ok(Command::Brightness(50))));
        results.send(fast(Done::Brightness(50))).unwrap();
        out.poll(at).unwrap();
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
            ["요약", "", "", "머신", "주식"]
        );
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
        out.animate_clock(&app, wall + chrono::Duration::seconds(1));
        out.poll(at).unwrap();
        let Command::Wide(frame) = commands.try_recv().unwrap() else {
            panic!()
        };
        out.animate_clock(&app, wall + chrono::Duration::seconds(2));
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
        out.animate_clock(&app, wall + chrono::Duration::seconds(10));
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
        out.animate_clock(&app, wall + chrono::Duration::seconds(13));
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
                out.animate_clock(&app, wall + chrono::Duration::seconds(1));
                out.poll(at).unwrap();
                let Command::Wide(frame) = commands.try_recv().unwrap() else {
                    panic!()
                };
                at += Duration::from_millis(8024);
                results.send(delayed(Done::Animation(frame), 8024)).unwrap();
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
    fn dirty_redraw_respects_backoff_even_when_partial_writes_are_disabled() {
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
            let done = match commands.try_recv().unwrap() {
                Command::Wide(frame) if partial => Done::Animation(frame),
                Command::Screen(frame, _) if !partial => Done::Screen(Sent {
                    frame,
                    icons: Icons::new(),
                    preview: None,
                    trace_id: None,
                }),
                _ => panic!(),
            };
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
        let (mut deck, _) = crate::runtime::connect(&mut app)?;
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
        let mut app = App::new(json!({"feature_page_switching": true}));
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

#[cfg(test)]
mod round_trip;
