//! In-memory replay buffer of encoded packets. Holds compressed data only, so
//! 60 s of 4K is a few hundred MB at most.

use std::collections::VecDeque;
use std::sync::mpsc::{SyncSender, TrySendError};
use std::sync::{Arc, Mutex};

use hindsight_encode::Packet;

/// Limit encoded media retained by the primary replay (including audio).
pub const REPLAY_MAX_BYTES: usize = 4_000_000_000;
pub const SCRUB_MAX_BYTES: usize = 512_000_000;

pub struct Replay {
    packets: VecDeque<Packet>,
    keep_us: i64,
    bytes: usize,
    newest_us: i64,
    max_bytes: usize,
    manual: bool,
    sink: Option<SyncSender<Packet>>,
    sink_error: Option<Arc<Mutex<Option<String>>>>,
}

impl Replay {
    pub fn new(buffer_secs: u32) -> Self {
        Self::with_limit(buffer_secs, REPLAY_MAX_BYTES)
    }

    pub fn with_limit(buffer_secs: u32, max_bytes: usize) -> Self {
        // Keep an extra GOP so a full-length clip can still start on a keyframe.
        Self { packets: VecDeque::new(), keep_us: (buffer_secs as i64 + 2) * 1_000_000, bytes: 0, newest_us: 0,
            max_bytes, manual: false, sink: None, sink_error: None }
    }

    /// Switch this fresh session to disk recording. Discard pre-start audio and
    /// never accumulate replay or scrub data during manual recording.
    pub fn start_manual(&mut self, sink: SyncSender<Packet>, error: Arc<Mutex<Option<String>>>) {
        self.packets.clear();
        self.bytes = 0;
        self.manual = true;
        self.sink = Some(sink);
        self.sink_error = Some(error);
    }

    pub fn close_manual(&mut self) {
        self.sink.take();
    }

    pub fn push(&mut self, p: Packet) {
        if self.manual {
            if let Some(sink) = &self.sink {
                if let Err(e) = sink.try_send(p) {
                    let message = match e {
                        TrySendError::Full(_) => "Recording disk could not keep up; recording stopped",
                        TrySendError::Disconnected(_) => "Recording writer stopped",
                    };
                    if let Some(error) = &self.sink_error {
                        let mut error = error.lock().unwrap();
                        if error.is_none() {
                            *error = Some(message.into());
                        }
                    }
                    self.sink.take();
                }
            }
            return;
        }
        self.newest_us = self.newest_us.max(p.dts);
        self.bytes += p.data.len();
        self.packets.push_back(p);
        while let Some(f) = self.packets.front() {
            if f.dts >= self.newest_us - self.keep_us && self.bytes <= self.max_bytes {
                break;
            }
            self.bytes -= f.data.len();
            self.packets.pop_front();
        }
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn span_secs(&self) -> f64 {
        match self.packets.front() {
            Some(f) => ((self.newest_us - f.dts).max(0) as f64 / 1e6 - 2.0).max(0.0),
            None => 0.0,
        }
    }

    /// Packets with pts in [from, to], sorted by dts (all-intra streams only).
    pub fn range(&self, from: i64, to: i64) -> Vec<Packet> {
        let mut out: Vec<Packet> = self.packets.iter().filter(|p| p.pts >= from && p.pts <= to).cloned().collect();
        out.sort_by_key(|p| p.dts);
        out
    }

    /// Packets for the `clip_us` before `end` (both on the recorder clock, µs),
    /// starting at a video keyframe, sorted by dts, plus the rebase timestamp.
    pub fn snapshot(&self, clip_us: i64, end: i64) -> Option<(Vec<Packet>, i64)> {
        let newest = self.packets.iter().filter(|p| p.stream == 0).map(|p| p.pts).max()?;
        let end = end.min(newest);
        let want = end - clip_us;
        let keyframes = self.packets.iter().filter(|p| p.stream == 0 && p.keyframe);
        // Latest keyframe at or before the wanted start, else the earliest one.
        let kf = keyframes
            .clone()
            .filter(|p| p.pts <= want)
            .max_by_key(|p| p.pts)
            .or_else(|| keyframes.min_by_key(|p| p.pts))?;
        let (kf_dts, base) = (kf.dts, kf.pts);
        let mut out: Vec<Packet> = self
            .packets
            .iter()
            // Video cut by dts so every reference a kept frame needs is kept too.
            .filter(|p| if p.stream == 0 { p.dts >= kf_dts && p.dts <= end } else { p.pts >= base && p.pts <= end })
            .cloned()
            .collect();
        out.sort_by_key(|p| p.dts);
        Some((out, base))
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    fn packet(pts: i64, bytes: usize, keyframe: bool) -> Packet {
        Packet { data: Arc::from(vec![0; bytes]), pts, dts: pts, duration: 1, keyframe, stream: 0 }
    }

    #[test]
    fn byte_limit_evicts_old_media_and_snapshot_starts_at_keyframe() {
        let mut replay = Replay::with_limit(1200, 8);
        replay.push(packet(0, 4, true));
        replay.push(packet(1_000_000, 4, false));
        replay.push(packet(2_000_000, 4, true));
        assert_eq!(replay.bytes(), 8);
        let (packets, base) = replay.snapshot(1_200_000_000, 2_000_000).unwrap();
        assert_eq!(base, 2_000_000);
        assert!(packets[0].keyframe);
    }

    #[test]
    fn manual_route_does_not_retain_media_and_reports_queue_overflow() {
        let mut replay = Replay::new(1200);
        replay.push(packet(0, 4, true));
        let (tx, rx) = sync_channel(1);
        let error = Arc::new(Mutex::new(None));
        replay.start_manual(tx, error.clone());
        replay.push(packet(1, 4, true));
        replay.push(packet(2, 4, false));
        assert_eq!(replay.bytes(), 0);
        assert!(error.lock().unwrap().is_some());
        assert_eq!(rx.recv().unwrap().pts, 1);
        assert!(rx.recv().is_err());
    }

    #[test]
    fn close_manual_disconnects_writer_after_pending_packets() {
        let mut replay = Replay::new(60);
        let (tx, rx) = sync_channel(2);
        replay.start_manual(tx, Arc::new(Mutex::new(None)));
        replay.push(packet(0, 4, true));
        replay.close_manual();
        assert_eq!(rx.recv().unwrap().pts, 0);
        assert!(rx.recv().is_err());
    }
}
