use super::reports;
use anyhow::{bail, Context, Result};
use hidapi::HidError;
use std::{
    thread,
    time::{Duration, Instant},
};

const PACKET_GAP: Duration = Duration::from_millis(1);
pub(crate) const SLOW_WRITE: Duration = Duration::from_millis(100);

/// Measure the transfer itself, excluding rendering and time in the worker queue.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct TransferTime {
    pub elapsed: Duration,
    pub longest_write: Duration,
}

// Never replay a partially written command here. Only the output scheduler knows
// whether this screen is still wanted and when the device is responsive again.
pub(super) fn send(
    cmd: u16,
    data: &[u8],
    mut write: impl FnMut(&[u8]) -> Result<usize, HidError>,
) -> Result<TransferTime> {
    let packets = reports(cmd, data);
    let began = Instant::now();
    let mut next = began;
    let mut longest_write = Duration::ZERO;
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
        // Warn immediately, but only once per command even if every packet stalls.
        if elapsed >= SLOW_WRITE && longest_write < SLOW_WRITE {
            eprintln!("warning: slow {}", position());
        }
        longest_write = longest_write.max(elapsed);
    }
    Ok(TransferTime {
        elapsed: began.elapsed(),
        longest_write,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn successful_transfer_reports_slow_packets_and_finishes_the_command() {
        let mut writes = 0;
        let timing = send(0x000d, &[42; 2041], |report| {
            writes += 1;
            if writes == 2 {
                thread::sleep(SLOW_WRITE);
            }
            Ok(report.len())
        })
        .unwrap();
        assert_eq!(writes, 3);
        assert!(timing.longest_write >= SLOW_WRITE);
        assert!(timing.elapsed >= timing.longest_write);
    }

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
