//! How long a Copy or a Move still takes, and how fast it goes.
//!
//! The time is split in two costs, measured as the operation runs: a cost
//! per byte copied and a cost per file (opening, creating, the rename at
//! the end, a round trip to a server). What is left is then
//! `bytes left × cost per byte + files left × cost per file`, so a thousand
//! small files after a large one are not promised in no time, and a Move
//! inside one disk, which copies nothing, is counted by its files alone.
//!
//! Both costs come from the last [`WINDOW`] of work, so the estimate follows
//! a link that got slower. The clock is the operation's own: it stands
//! still while a question waits for an answer.

use std::collections::VecDeque;
use std::time::Duration;

/// The stretch of work the costs are taken from.
const WINDOW: Duration = Duration::from_secs(10);
/// One sample is kept for each of these.
const SAMPLE: Duration = Duration::from_millis(500);
/// Nothing is said before this much work: the first blocks say little.
const WARM_UP: Duration = Duration::from_secs(2);
/// What is shown changes this often, not at every frame.
const REFRESH: Duration = Duration::from_secs(1);

/// The totals at a moment of the operation's clock.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Sample {
    clock: Duration,
    /// The part of `clock` spent copying bytes, and the rest.
    byte_time: Duration,
    file_time: Duration,
    /// Bytes copied (not the ones of a file skipped or renamed).
    bytes: u64,
    /// Files finished, skipped or failed.
    files: u64,
}

/// What the footer shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Estimate {
    pub left: Duration,
    /// Bytes per second, when bytes were copied lately.
    pub rate: Option<u64>,
}

#[derive(Debug, Default)]
pub struct Pace {
    now: Sample,
    /// Oldest first; the first one is at least [`WINDOW`] old once the
    /// operation has run that long.
    samples: VecDeque<Sample>,
    shown: Option<Estimate>,
    shown_at: Duration,
}

impl Pace {
    /// A stretch of work: `wall` on the clock, of which the operation spent
    /// `byte_work` copying and `file_work` on everything else (the rest of
    /// `wall`, the drawing of the screen, is shared between the two in the
    /// same proportion), with `bytes` copied and `files` done in it.
    pub fn record(
        &mut self,
        wall: Duration,
        byte_work: Duration,
        file_work: Duration,
        bytes: u64,
        files: u64,
    ) {
        let work = byte_work + file_work;
        let byte_share = if work.is_zero() {
            if bytes > 0 { 1.0 } else { 0.0 }
        } else {
            byte_work.as_secs_f64() / work.as_secs_f64()
        };
        let byte_time = wall.mul_f64(byte_share);
        self.now.clock += wall;
        self.now.byte_time += byte_time;
        self.now.file_time += wall.saturating_sub(byte_time);
        self.now.bytes += bytes;
        self.now.files += files;

        let last = self.samples.back().map_or(Duration::ZERO, |s| s.clock);
        if self.samples.is_empty() {
            self.samples.push_back(Sample::default());
        }
        if self.now.clock.saturating_sub(last) >= SAMPLE {
            self.samples.push_back(self.now);
        }
        // Keep one sample at least a window old, and none older than it.
        while self.samples.len() > 1
            && self.now.clock.saturating_sub(self.samples[1].clock) >= WINDOW
        {
            self.samples.pop_front();
        }
    }

    /// Works the estimate out again, if the one shown is old enough.
    /// `bytes_left` are the bytes still to copy and `files_left` the files
    /// still to do, the one being copied included.
    pub fn refresh(&mut self, bytes_left: u64, files_left: u64) {
        let due = match self.shown {
            Some(_) => self.now.clock.saturating_sub(self.shown_at) >= REFRESH,
            None => true,
        };
        if due {
            self.shown = self.estimate(bytes_left, files_left);
            self.shown_at = self.now.clock;
        }
    }

    /// The estimate last worked out by [`Pace::refresh`].
    pub fn shown(&self) -> Option<Estimate> {
        self.shown
    }

    /// Tests only: an estimate as if it had been worked out.
    #[cfg(test)]
    pub fn show(&mut self, estimate: Estimate) {
        self.shown = Some(estimate);
    }

    fn estimate(&self, bytes_left: u64, files_left: u64) -> Option<Estimate> {
        if self.now.clock < WARM_UP {
            return None;
        }
        let window = self.samples.front().copied().unwrap_or_default();
        let whole = Sample::default();
        // The cost from the window, or from the whole run when the window
        // has none of it (ten seconds inside one big file finish no file).
        let per_byte = [window, whole].into_iter().find_map(|from| {
            let bytes = self.now.bytes - from.bytes;
            (bytes > 0).then(|| (self.now.byte_time - from.byte_time).as_secs_f64() / bytes as f64)
        });
        let per_file = [window, whole].into_iter().find_map(|from| {
            let files = self.now.files - from.files;
            (files > 0).then(|| (self.now.file_time - from.file_time).as_secs_f64() / files as f64)
        });
        let for_bytes = match (bytes_left, per_byte) {
            (0, _) => 0.0,
            (left, Some(cost)) => left as f64 * cost,
            // Bytes to copy and none copied yet: nothing to go by.
            (_, None) => return None,
        };
        let for_files = files_left as f64 * per_file.unwrap_or(0.0);
        let secs = for_bytes + for_files;
        if !secs.is_finite() {
            return None;
        }
        let bytes = self.now.bytes - window.bytes;
        let took = (self.now.clock - window.clock).as_secs_f64();
        let rate = (bytes > 0 && took > 0.0).then_some((bytes as f64 / took) as u64);
        Some(Estimate {
            // Up to the next second: "0:00" would say it is over.
            left: Duration::from_secs(secs.min(u32::MAX as f64).ceil() as u64),
            rate,
        })
    }
}

/// "0:07", "12:05", "3:04:05": minutes and seconds, with the hours when
/// there are any.
pub fn clock(left: Duration) -> String {
    let secs = left.as_secs();
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    fn secs(s: f64) -> Duration {
        Duration::from_secs_f64(s)
    }

    /// `n` stretches of 0.1 s, each all copying, with `bytes` in each.
    fn copying(pace: &mut Pace, n: usize, bytes: u64) {
        for _ in 0..n {
            pace.record(secs(0.1), secs(0.1), Duration::ZERO, bytes, 0);
        }
    }

    #[test]
    fn nothing_is_said_before_the_warm_up() {
        let mut pace = Pace::default();
        copying(&mut pace, 19, MIB);
        pace.refresh(100 * MIB, 1);
        assert_eq!(pace.shown(), None);
        copying(&mut pace, 1, MIB);
        pace.refresh(100 * MIB, 1);
        assert!(pace.shown().is_some());
    }

    #[test]
    fn one_big_file_at_a_steady_rate() {
        let mut pace = Pace::default();
        // 10 MiB/s for 5 s; 100 MiB left.
        copying(&mut pace, 50, MIB);
        pace.refresh(100 * MIB, 1);
        let e = pace.shown().unwrap();
        assert_eq!(e.left, Duration::from_secs(10));
        let rate = e.rate.unwrap() as f64 / MIB as f64;
        assert!((rate - 10.0).abs() < 0.01, "{rate} MiB/s");
    }

    #[test]
    fn the_time_between_the_steps_counts() {
        let mut pace = Pace::default();
        // Each 0.1 s on the clock had only 0.05 s of copying in it.
        for _ in 0..50 {
            pace.record(secs(0.1), secs(0.05), Duration::ZERO, MIB, 0);
        }
        pace.refresh(100 * MIB, 1);
        assert_eq!(pace.shown().unwrap().left, Duration::from_secs(10));
    }

    #[test]
    fn small_files_after_a_large_one_cost_their_own_time() {
        let mut pace = Pace::default();
        // A large file: 3 s at 100 MiB/s.
        copying(&mut pace, 30, 10 * MIB);
        // Then 200 files of 1 KiB, each 20 ms of opening and closing and
        // next to nothing of copying.
        for _ in 0..200 {
            pace.record(secs(0.02), secs(0.0001), secs(0.0199), 1024, 1);
        }
        // 1,000 such files left: 1 MiB, which the rate alone would promise
        // at once.
        pace.refresh(1000 * 1024, 1000);
        let left = pace.shown().unwrap().left;
        assert!(
            (19..=21).contains(&left.as_secs()),
            "1,000 files at 20 ms each: {left:?}"
        );
    }

    #[test]
    fn a_move_that_copies_nothing_goes_by_its_files() {
        let mut pace = Pace::default();
        // Renames over a slow link: 50 ms each, no byte copied.
        for _ in 0..60 {
            pace.record(secs(0.05), Duration::ZERO, secs(0.05), 0, 1);
        }
        pace.refresh(0, 100);
        let e = pace.shown().unwrap();
        assert_eq!(e.left, Duration::from_secs(5));
        assert_eq!(e.rate, None, "no bytes, no rate");
    }

    #[test]
    fn bytes_to_copy_and_none_copied_yet_gives_nothing() {
        let mut pace = Pace::default();
        // Three seconds making directories.
        for _ in 0..30 {
            pace.record(secs(0.1), Duration::ZERO, secs(0.1), 0, 1);
        }
        pace.refresh(100 * MIB, 5);
        assert_eq!(pace.shown(), None);
    }

    #[test]
    fn the_estimate_follows_a_link_that_got_slower() {
        let mut pace = Pace::default();
        // 60 s at 10 MiB/s, then 15 s at 1 MiB/s.
        copying(&mut pace, 600, MIB);
        copying(&mut pace, 150, MIB / 10);
        pace.refresh(60 * MIB, 1);
        let left = pace.shown().unwrap().left.as_secs();
        assert!(
            (58..=62).contains(&left),
            "by the last ten seconds, not the whole run: {left} s"
        );
        assert!(pace.samples.len() <= 2 + (WINDOW.as_millis() / SAMPLE.as_millis()) as usize);
    }

    #[test]
    fn what_is_shown_changes_once_a_second() {
        let mut pace = Pace::default();
        copying(&mut pace, 30, MIB);
        pace.refresh(100 * MIB, 1);
        let first = pace.shown();
        copying(&mut pace, 5, MIB);
        pace.refresh(95 * MIB, 1);
        assert_eq!(pace.shown(), first, "half a second later");
        copying(&mut pace, 5, MIB);
        pace.refresh(90 * MIB, 1);
        assert_ne!(pace.shown(), first);
    }

    #[test]
    fn the_clock_has_hours_only_when_there_are_any() {
        assert_eq!(clock(Duration::from_secs(7)), "0:07");
        assert_eq!(clock(Duration::from_secs(725)), "12:05");
        assert_eq!(clock(Duration::from_secs(3 * 3600 + 4 * 60 + 5)), "3:04:05");
    }
}
