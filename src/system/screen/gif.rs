//! GIF playback on the wide key. Frames go out in order, each after its own delay and never
//! before the previous one arrived, so a large frame slows the GIF down instead of skipping.
//! It shares the clock's path: `0x000d` transfers, `Rate` pacing, and the pauses after
//! navigation, during notifications, while the wide key is held and without partial writes.
use super::{presentation, Arc, Frame, Output};
use crate::deck::Picture;
use crate::features::wide_gif::{transfer_ms, Animation};
use std::time::{Duration, Instant};

/// The part of a transfer explained by the frame's size (measured about 1.2 ms per KB). Only
/// the rest counts as the device being slow.
pub(super) fn size_allowance(picture: &Picture) -> Duration {
    Duration::from_secs_f64((transfer_ms(picture.bytes()) - transfer_ms(0)) / 1000.)
}

impl Output {
    /// Whether a GIF frame has had its delay. The runtime then advances it without waiting
    /// for the clock's next 15 fps tick, so a 70 ms frame lasts 70 ms, not two ticks.
    pub fn gif_frame_due(&self, now: Instant) -> bool {
        self.gif_timer.is_some() && now >= self.gif_due
    }

    /// The frame now playing, when `frame` redraws the same place with the same GIF.
    pub(super) fn playing_gif(&self, frame: &Frame) -> Option<crate::deck::Wide> {
        let id = frame.wide.picture_frame()?.id;
        let wanted = self.wanted.as_ref()?;
        (wanted.same_target(frame) && wanted.wide.picture_frame()?.id == id)
            .then(|| wanted.wide.clone())
    }

    /// Ask for the next frame once the one on the device has had its delay. A frame's delay
    /// starts when it was asked for; one that came with a whole screen (the first frame after
    /// navigation) starts its delay when it is first seen here.
    pub(super) fn advance_gif(&mut self, animation: &Arc<Animation>, now: Instant) {
        let Some(frame) = &mut self.wanted else {
            return;
        };
        let shown = self
            .sent
            .as_ref()
            .is_some_and(|sent| sent.wide == frame.wide);
        if !shown || animation.len() < 2 {
            return;
        }
        let current = frame
            .wide
            .picture_frame()
            .filter(|picture| picture.id == animation.id)
            .map_or(0, |picture| picture.index);
        if self.gif_timer != Some((animation.id, current)) {
            self.gif_timer = Some((animation.id, current));
            self.gif_due = now + Duration::from_millis(animation.delay(current).into());
            return;
        }
        if now < self.gif_due {
            return;
        }
        let next = (current + 1) % animation.len();
        Arc::make_mut(frame).wide = presentation::clock::gif_frame(animation, next);
        self.gif_timer = Some((animation.id, next));
        // Keep the GIF's own rhythm by counting from when this frame was due, unless a slow
        // transfer has put it a whole delay behind.
        let delay = Duration::from_millis(animation.delay(next).into());
        let base = if now.duration_since(self.gif_due) < delay {
            self.gif_due
        } else {
            now
        };
        self.gif_due = base + delay;
    }
}
