use super::reports;
use anyhow::{bail, Context, Result};
use hidapi::HidError;
use std::{
    thread,
    time::{Duration, Instant},
};

const PACKET_GAP: Duration = Duration::from_millis(1);

// Never replay a partially written command here. Only the output scheduler knows
// whether this screen is still wanted and when the device is responsive again.
pub(super) fn send(
    cmd: u16,
    data: &[u8],
    mut write: impl FnMut(&[u8]) -> Result<usize, HidError>,
) -> Result<()> {
    let packets = reports(cmd, data);
    let mut next = Instant::now();
    for (index, report) in packets.iter().enumerate() {
        if let Some(wait) = next.checked_duration_since(Instant::now()) {
            thread::sleep(wait);
        }
        let start = Instant::now();
        next = start + PACKET_GAP;
        let result = write(report);
        let elapsed = start.elapsed();
        let position = || {
            format!(
                "HID cmd={cmd:#06x} packet={}/{} write={}ms",
                index + 1,
                packets.len(),
                elapsed.as_millis()
            )
        };
        let written = result.with_context(position)?;
        if written != report.len() {
            bail!("{}: short HID write {written}/{}", position(), report.len());
        }
        if elapsed >= Duration::from_millis(100) {
            eprintln!("warning: slow {}", position());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_frame_stops_at_first_failure_without_replay() {
        let mut writes = 0;
        let error = send(1, &[42; 2041], |r| {
            writes += 1;
            if writes == 2 {
                return Err(HidError::HidApiError {
                    message: "IOHIDDeviceSetReport failed: (0xE00002BC)".into(),
                });
            }
            Ok(r.len())
        })
        .unwrap_err();
        assert_eq!(writes, 2);
        assert!(format!("{error:#}").contains("packet=2/3"));
        assert!(error.is::<HidError>());
    }

    #[test]
    fn short_write_is_not_success() {
        assert!(send(6, b"clock", |_| Ok(12))
            .unwrap_err()
            .to_string()
            .contains("short HID write"));
    }
}
