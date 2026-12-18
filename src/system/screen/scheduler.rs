use super::{Command, Instant, Output, Result};

impl Output {
    pub(super) fn schedule(&mut self, now: Instant) -> Result<()> {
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
        } else if !navigating && self.applied != Some(self.brightness) {
            self.dispatch(Command::Brightness(self.brightness))?;
        } else if now >= self.clock_due && !navigating {
            self.dispatch(Command::Clock)?;
        } else if now >= self.next_frame && self.sent != self.wanted {
            if let Some(frame) = &self.wanted {
                // A partial manifest must be relative to the last successful
                // transmission, never to an intermediate frame we skipped.
                let animation = self.animation_pending();
                // Dirty redraws and timer ticks share the same final gate.
                if !navigating && self.pacing.waiting_for_probe() {
                    return Ok(());
                }
                if animation {
                    if !self.partial_enabled || !self.pacing.animation_due(now) {
                        return Ok(());
                    }
                    self.pacing.started_animation(now);
                }
                let command = if animation {
                    Command::Wide(frame.clone())
                } else {
                    Command::Screen(frame.clone(), self.trace.take())
                };
                self.dispatch(command)?;
            }
        }
        Ok(())
    }
}
