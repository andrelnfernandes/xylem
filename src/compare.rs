//! The line diff behind the two-file comparison (`J`, docs/plans/jfc.md).
//!
//! Pure and bounded: both sides are hostile, so the work runs under a
//! deadline, the lines compared per side are capped, and every pass over the
//! rows is linear.

// Nothing outside the tests calls this yet; the J view (next tasks) will.
#![allow(dead_code)]

use similar::{Algorithm, DiffOp, capture_diff_slices_deadline};
use std::time::{Duration, Instant};

/// Time given to the line diff; past it the result is correct but coarser.
pub const DIFF_TIME: Duration = Duration::from_secs(3);
/// Lines compared per side; past it only the start is compared.
pub const MAX_LINES: usize = 1_000_000;
/// The in-line word diff only runs on lines of at most this many characters.
pub const INLINE_MAX_CHARS: usize = 10_000;
/// Time given to the word diff of one line.
pub const INLINE_TIME: Duration = Duration::from_millis(50);
/// Time given to all the word diffs together.
pub const INLINE_BUDGET: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Same,
    Removed,
    Added,
    Changed,
}

/// One screen row: the line index of each side (`None` is padding).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub kind: Kind,
}

/// What the whole difference amounts to, when it is nothing more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Only {
    LineEnds,
    TrailingSpace,
}

#[derive(Debug, Default)]
pub struct Diff {
    pub rows: Vec<Row>,
    pub approximate: bool,
    pub removed: usize,
    pub added: usize,
    pub changed: usize,
    /// Index in `rows` of the first row of each run of differing rows.
    pub hunks: Vec<usize>,
    pub only: Option<Only>,
    /// How many lines of each side were compared, when any side was cut.
    pub horizon: Option<(usize, usize)>,
}

impl Diff {
    /// True only when nothing differs, the diff is exact and no side was cut.
    pub fn identical(&self) -> bool {
        self.removed == 0
            && self.added == 0
            && self.changed == 0
            && !self.approximate
            && self.horizon.is_none()
    }
}

pub struct SideText<'a> {
    pub lines: &'a [String],
    /// The file was longer than what was read.
    pub cut: bool,
}

pub fn diff_lines(left: SideText<'_>, right: SideText<'_>, deadline: Instant) -> Diff {
    let (ll, rl) = (left.lines.len(), right.lines.len());
    // A cut side is compared to its last line read; the other side goes no
    // further, so what lies past the cut never shows as inserted.
    let mut limit = MAX_LINES;
    if left.cut {
        limit = limit.min(ll);
    }
    if right.cut {
        limit = limit.min(rl);
    }
    let (hl, hr) = (ll.min(limit), rl.min(limit));
    let cut = left.cut || right.cut || ll > hl || rl > hr;

    let (old, new) = (&left.lines[..hl], &right.lines[..hr]);
    let ops = capture_diff_slices_deadline(Algorithm::Myers, old, new, Some(deadline));
    let approximate = Instant::now() >= deadline;

    let mut d = Diff {
        approximate,
        horizon: cut.then_some((hl, hr)),
        ..Diff::default()
    };
    let push = |d: &mut Diff, left: Option<usize>, right: Option<usize>, kind: Kind| {
        match kind {
            Kind::Same => {}
            Kind::Removed => d.removed += 1,
            Kind::Added => d.added += 1,
            Kind::Changed => d.changed += 1,
        }
        d.rows.push(Row { left, right, kind });
    };
    for op in ops {
        match op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for k in 0..len {
                    push(&mut d, Some(old_index + k), Some(new_index + k), Kind::Same);
                }
            }
            DiffOp::Delete {
                old_index, old_len, ..
            } => {
                for k in 0..old_len {
                    push(&mut d, Some(old_index + k), None, Kind::Removed);
                }
            }
            DiffOp::Insert {
                new_index, new_len, ..
            } => {
                for k in 0..new_len {
                    push(&mut d, None, Some(new_index + k), Kind::Added);
                }
            }
            DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                for k in 0..old_len.max(new_len) {
                    let l = (k < old_len).then_some(old_index + k);
                    let r = (k < new_len).then_some(new_index + k);
                    let kind = match (l, r) {
                        (Some(_), Some(_)) => Kind::Changed,
                        (Some(_), None) => Kind::Removed,
                        _ => Kind::Added,
                    };
                    push(&mut d, l, r, kind);
                }
            }
        }
    }

    let mut in_hunk = false;
    for (i, row) in d.rows.iter().enumerate() {
        let differs = row.kind != Kind::Same;
        if differs && !in_hunk {
            d.hunks.push(i);
        }
        in_hunk = differs;
    }
    d.only = only_whitespace(&d, old, new);
    d
}

/// A linear pass: does every differing row pair lines that differ only in
/// the final `\r`, or only in trailing spaces and tabs?
fn only_whitespace(d: &Diff, old: &[String], new: &[String]) -> Option<Only> {
    if d.changed == 0 || d.removed != 0 || d.added != 0 || old.len() != new.len() {
        return None;
    }
    let all = |norm: fn(&str) -> &str| {
        d.rows.iter().filter(|r| r.kind == Kind::Changed).all(|r| {
            match (
                r.left.and_then(|i| old.get(i)),
                r.right.and_then(|i| new.get(i)),
            ) {
                (Some(a), Some(b)) => norm(a) == norm(b),
                _ => false,
            }
        })
    };
    if all(|s| s.strip_suffix('\r').unwrap_or(s)) {
        Some(Only::LineEnds)
    } else if all(|s| s.trim_end_matches([' ', '\t'])) {
        Some(Only::TrailingSpace)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn far() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }
    fn side(l: &[String]) -> SideText<'_> {
        SideText {
            lines: l,
            cut: false,
        }
    }

    #[test]
    fn equal_files_are_identical() {
        let a = s(&["x", "y"]);
        let d = diff_lines(side(&a), side(&a), far());
        assert!(d.identical());
        assert_eq!((d.removed, d.added, d.changed), (0, 0, 0));
    }

    #[test]
    fn a_changed_line_pairs_left_and_right() {
        let (a, b) = (s(&["a", "b", "c"]), s(&["a", "B", "c", "d"]));
        let d = diff_lines(side(&a), side(&b), far());
        assert_eq!(
            d.rows[1],
            Row {
                left: Some(1),
                right: Some(1),
                kind: Kind::Changed
            }
        );
        assert_eq!(
            d.rows[3],
            Row {
                left: None,
                right: Some(3),
                kind: Kind::Added
            }
        );
        assert_eq!((d.changed, d.added, d.removed), (1, 1, 0));
        assert_eq!(d.hunks, vec![1, 3]); // split by the "c" line
    }

    #[test]
    fn a_cut_side_is_compared_only_to_its_horizon() {
        let a = s(&["1", "2"]);
        let b = s(&["1", "2", "3", "4"]);
        let d = diff_lines(
            SideText {
                lines: &a,
                cut: true,
            },
            side(&b),
            far(),
        );
        assert_eq!(d.added, 0, "nothing past the cut shows as inserted");
        assert_eq!(d.horizon, Some((2, 2)));
        assert!(!d.identical());
    }

    #[test]
    fn only_line_ends_or_trailing_space_is_said() {
        let (a, b) = (s(&["x\r", "y"]), s(&["x", "y"]));
        assert_eq!(
            diff_lines(side(&a), side(&b), far()).only,
            Some(Only::LineEnds)
        );
        let (a, b) = (s(&["x  ", "y"]), s(&["x", "y"]));
        assert_eq!(
            diff_lines(side(&a), side(&b), far()).only,
            Some(Only::TrailingSpace)
        );
        let (a, b) = (s(&["x1", "y"]), s(&["x", "y"]));
        assert_eq!(diff_lines(side(&a), side(&b), far()).only, None);
    }

    #[test]
    fn past_the_deadline_the_diff_is_approximate_and_still_correct() {
        // 20,000 shuffled lines on one side, another order on the other
        let a: Vec<String> = (0..20_000)
            .map(|i| format!("{}", (i * 7919) % 20_000))
            .collect();
        let b: Vec<String> = (0..20_000)
            .map(|i| format!("{}", (i * 104_729) % 20_000))
            .collect();
        let t = Instant::now();
        let d = diff_lines(
            side(&a),
            side(&b),
            Instant::now() + Duration::from_millis(50),
        );
        assert!(t.elapsed() < Duration::from_secs(2));
        assert!(d.approximate);
        // correct: both sides rebuild from the rows, in order
        let right: Vec<&str> = d
            .rows
            .iter()
            .filter_map(|r| r.right.map(|i| b[i].as_str()))
            .collect();
        let left: Vec<&str> = d
            .rows
            .iter()
            .filter_map(|r| r.left.map(|i| a[i].as_str()))
            .collect();
        assert_eq!(right, b.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(left, a.iter().map(String::as_str).collect::<Vec<_>>());
    }

    #[test]
    fn more_than_max_lines_is_cut_and_said() {
        let a: Vec<String> = vec!["x".into(); MAX_LINES + 5];
        let d = diff_lines(side(&a), side(&a), far());
        assert_eq!(d.horizon, Some((MAX_LINES, MAX_LINES)));
        assert!(!d.identical());
    }
}
