//! Optional phase timings. Kept outside Frame equality and the HTTP contract.
use super::Frame;
use crate::deck::TransferTime;
use std::time::Instant;

#[derive(Clone, Copy)]
pub(super) struct Trace {
    pub(super) origin: Instant,
    pub(super) ready: Instant,
    pub(super) id: u64,
    pub(super) wait: &'static str,
}

impl Trace {
    pub(super) fn sent(
        self,
        frame: &Frame,
        received: Instant,
        timing: TransferTime,
        bytes: usize,
        cached: bool,
    ) {
        let finished = Instant::now();
        let unix = chrono::Utc::now().timestamp_millis();
        let start = finished - timing.elapsed;
        let us = |at: Instant| at.duration_since(self.origin).as_micros();
        let view = frame.view.as_ref().map_or("-", |v| v.view_id.as_str());
        let packets = 1 + bytes.saturating_sub(1016).div_ceil(1024);
        eprintln!(
            "deck-timing view={view} frame={} t1_us={} t2_us={} t3_us={} t4_us={} t4_unix_ms={unix} wait={} cached={cached} bytes={bytes} packets={packets} max_write_us={}",
            self.id, us(self.ready), us(received), us(start), us(finished),
            self.wait, timing.longest_write.as_micros()
        );
    }
}
