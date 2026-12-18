use super::{Command, Completion, Device, Done, Instant, KeyCache, Renderer, Sent};
use crate::deck;
use anyhow::Context;

pub(super) fn write(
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
            let cached = trace.is_some() && cache.contains(&frame);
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
