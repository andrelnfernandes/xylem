//! The line diff behind the two-file comparison (`J`, docs/plans/jfc.md).
//!
//! Pure and bounded: both sides are hostile, so the work runs under a
//! deadline, the lines compared per side are capped, and every pass over the
//! rows is linear.

use similar::{Algorithm, DiffOp, DiffTag, capture_diff_slices_deadline};
use std::io::{self, Read};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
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
    /// The files' bytes differ, though their text may not (a BOM, the
    /// final line end, the encoding): set by whoever had the bytes.
    pub bytes_differ: bool,
}

impl Diff {
    /// True only when nothing differs, the diff is exact and no side was
    /// cut: the same text, line by line.
    pub fn same_text(&self) -> bool {
        self.removed == 0
            && self.added == 0
            && self.changed == 0
            && !self.approximate
            && self.horizon.is_none()
    }

    /// The same text, and the same bytes.
    pub fn identical(&self) -> bool {
        self.same_text() && !self.bytes_differ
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
    // "Only the line ends differ" says nothing about what lies past a cut.
    d.only = if cut {
        None
    } else {
        only_whitespace(&d, old, new)
    };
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
    } else if all(|s| {
        s.strip_suffix('\r')
            .unwrap_or(s)
            .trim_end_matches([' ', '\t'])
    }) {
        Some(Only::TrailingSpace)
    } else {
        None
    }
}

/// The changed byte ranges of a pair of lines, on `char` boundaries.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Inline {
    pub left: Vec<Range<usize>>,
    pub right: Vec<Range<usize>>,
}

/// Splits a line into tokens: runs of alphanumerics and `_`, runs of
/// whitespace, or one other character each. Returns the byte range of each.
fn tokens(s: &str) -> Vec<Range<usize>> {
    #[derive(PartialEq, Clone, Copy)]
    enum Class {
        Word,
        Space,
        Other,
    }
    let class = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            Class::Word
        } else if c.is_whitespace() {
            Class::Space
        } else {
            Class::Other
        }
    };
    let mut out: Vec<Range<usize>> = Vec::new();
    let mut prev: Option<Class> = None;
    for (i, c) in s.char_indices() {
        let k = class(c);
        match out.last_mut() {
            Some(last) if prev == Some(k) && k != Class::Other => last.end = i + c.len_utf8(),
            _ => out.push(i..i + c.len_utf8()),
        }
        prev = Some(k);
    }
    out
}

/// Adds `r` to `out`, joining it to the last range when they touch.
fn push_merged(out: &mut Vec<Range<usize>>, r: Range<usize>) {
    match out.last_mut() {
        Some(last) if last.end == r.start => last.end = r.end,
        _ => out.push(r),
    }
}

/// The words that differ between two lines, or `None` when either line is
/// longer than `INLINE_MAX_CHARS` or the deadline has passed (the whole line
/// then stays marked).
pub fn inline(old: &str, new: &str, deadline: Instant) -> Option<Inline> {
    // `take` bounds the count without walking a huge line to its end.
    let too_long = |s: &str| s.chars().take(INLINE_MAX_CHARS + 1).count() > INLINE_MAX_CHARS;
    if too_long(old) || too_long(new) || Instant::now() >= deadline {
        return None;
    }
    let (ot, nt) = (tokens(old), tokens(new));
    let (os, ns): (Vec<&str>, Vec<&str>) = (
        ot.iter().map(|r| &old[r.clone()]).collect(),
        nt.iter().map(|r| &new[r.clone()]).collect(),
    );
    let ops = capture_diff_slices_deadline(Algorithm::Myers, &os, &ns, Some(deadline));
    if Instant::now() >= deadline {
        return None;
    }
    let mut out = Inline::default();
    for op in ops {
        let (tag, o, n) = op.as_tag_tuple();
        if tag == DiffTag::Equal {
            continue;
        }
        for r in &ot[o] {
            push_merged(&mut out.left, r.clone());
        }
        for r in &nt[n] {
            push_merged(&mut out.right, r.clone());
        }
    }
    Some(out)
}

/// Bytes read per side between two looks at the stop flag.
const BLOCK: usize = 64 * 1024;

/// How two binary files compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bytes {
    /// Both sides are the same `size` bytes.
    Equal { size: u64 },
    /// The first byte that differs is at `at`; `left` and `right` are the
    /// total sizes of the sides (a side that ends first makes `at` its size).
    Differ { at: u64, left: u64, right: u64 },
    /// The stop flag was set. While comparing, `at` is the bytes already
    /// compared. While counting the sizes after a difference, it is the
    /// bytes counted on the side that stopped; when both sides stopped (the
    /// flag stays set, so the right one stops as soon as it starts), the
    /// left side's count.
    Stopped { at: u64 },
}

/// Reads until `buf` is full or the side ends; short reads are normal and
/// interrupted reads are retried. Returns the bytes in `buf`.
fn fill(r: &mut dyn Read, buf: &mut [u8]) -> io::Result<usize> {
    let mut n = 0;
    while n < buf.len() {
        match r.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => n += k,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

/// Reads the rest of a side only to count it, a block at a time. `Err(at)`
/// means the stop flag was set after `at` bytes.
fn count_rest(
    r: &mut dyn Read,
    mut known: u64,
    buf: &mut [u8],
    stop: &AtomicBool,
) -> io::Result<Result<u64, u64>> {
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(Err(known));
        }
        let n = fill(r, buf)?;
        known += n as u64;
        if n < buf.len() {
            return Ok(Ok(known));
        }
    }
}

/// Compares two streams byte by byte in 64 KiB blocks, with no size limit,
/// looking at `stop` before every block. After the first difference each
/// side is still read to its end, only to count its size.
pub fn compare_bytes(a: &mut dyn Read, b: &mut dyn Read, stop: &AtomicBool) -> io::Result<Bytes> {
    let (mut ba, mut bb) = (vec![0u8; BLOCK], vec![0u8; BLOCK]);
    let mut pos: u64 = 0;
    loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(Bytes::Stopped { at: pos });
        }
        let (na, nb) = (fill(a, &mut ba)?, fill(b, &mut bb)?);
        let common = na.min(nb);
        let diff = ba[..common]
            .iter()
            .zip(&bb[..common])
            .position(|(x, y)| x != y);
        let at = match diff {
            Some(i) => pos + i as u64,
            None if na != nb => pos + common as u64,
            None if na < BLOCK => {
                return Ok(Bytes::Equal {
                    size: pos + na as u64,
                });
            }
            None => {
                pos += BLOCK as u64;
                continue;
            }
        };
        // Different: a side that filled its block may have more to count.
        let left = if na < BLOCK {
            Ok(pos + na as u64)
        } else {
            count_rest(a, pos + na as u64, &mut ba, stop)?
        };
        let right = if nb < BLOCK {
            Ok(pos + nb as u64)
        } else {
            count_rest(b, pos + nb as u64, &mut bb, stop)?
        };
        return Ok(match (left, right) {
            (Ok(left), Ok(right)) => Bytes::Differ { at, left, right },
            (Err(at), _) | (_, Err(at)) => Bytes::Stopped { at },
        });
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
    fn trailing_space_before_a_crlf_is_said() {
        let (a, b) = (s(&["a  \r", "y\r"]), s(&["a\r", "y\r"]));
        assert_eq!(
            diff_lines(side(&a), side(&b), far()).only,
            Some(Only::TrailingSpace)
        );
        // Line ends alone are still told as such.
        let (a, b) = (s(&["a\r", "y"]), s(&["a", "y"]));
        assert_eq!(
            diff_lines(side(&a), side(&b), far()).only,
            Some(Only::LineEnds)
        );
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

    #[test]
    fn nothing_is_said_about_line_ends_past_a_cut() {
        let (a, b) = (s(&["x\r", "y"]), s(&["x", "y", "z"]));
        let d = diff_lines(
            SideText {
                lines: &a,
                cut: true,
            },
            side(&b),
            far(),
        );
        assert_eq!(d.horizon, Some((2, 2)));
        assert_eq!(d.only, None);
    }

    #[test]
    fn inline_marks_only_the_changed_word() {
        let i = inline("listen 80;", "listen 443 ssl;", far()).unwrap();
        assert_eq!(&"listen 80;"[i.left[0].clone()], "80");
        // "443", the space and "ssl" are all new and touch: one merged range
        assert_eq!(i.left.len(), 1);
        assert_eq!(i.right.len(), 1);
        assert_eq!(&"listen 443 ssl;"[i.right[0].clone()], "443 ssl");
    }

    #[test]
    fn inline_respects_char_boundaries() {
        let i = inline("ação", "acão", far()).unwrap();
        assert!(!i.left.is_empty());
        assert!(
            i.left
                .iter()
                .all(|r| "ação".is_char_boundary(r.start) && "ação".is_char_boundary(r.end))
        );
        assert!(
            i.right
                .iter()
                .all(|r| "acão".is_char_boundary(r.start) && "acão".is_char_boundary(r.end))
        );
    }

    #[test]
    fn a_huge_line_gets_no_inline_diff() {
        let long = "a ".repeat(INLINE_MAX_CHARS);
        assert!(inline(&long, "b", far()).is_none());
        assert!(inline("b", &long, far()).is_none());
    }

    #[test]
    fn inline_merges_adjacent_ranges_and_ignores_equal_lines() {
        let i = inline("foo(bar)", "foo[bazz]", far()).unwrap();
        assert_eq!(i.left, vec![3..8]);
        assert_eq!(i.right, vec![3..9]);
        let same = inline("same", "same", far()).unwrap();
        assert!(same.left.is_empty() && same.right.is_empty());
    }

    #[test]
    fn inline_past_the_deadline_is_none_or_in_bounds() {
        let (a, b) = ("a b ".repeat(2_000), "b a ".repeat(2_000));
        if let Some(i) = inline(&a, &b, Instant::now()) {
            assert!(
                i.left
                    .iter()
                    .all(|r| r.end <= a.len() && a.is_char_boundary(r.end))
            );
            assert!(
                i.right
                    .iter()
                    .all(|r| r.end <= b.len() && b.is_char_boundary(r.end))
            );
        }
    }

    #[test]
    fn inline_char_boundaries_with_non_ascii_neighbours() {
        for (old, new, left, right) in
            [("a ção!", "a ção?", "!", "?"), ("x « y", "x » y", "«", "»")]
        {
            let i = inline(old, new, far()).unwrap();
            for (s, rs) in [(old, &i.left), (new, &i.right)] {
                assert!(rs.iter().all(|r| s.is_char_boundary(r.start)
                    && s.is_char_boundary(r.end)
                    && r.end <= s.len()));
            }
            assert_eq!(i.left.len(), 1);
            assert_eq!(i.right.len(), 1);
            assert_eq!(&old[i.left[0].clone()], left);
            assert_eq!(&new[i.right[0].clone()], right);
        }
    }

    #[test]
    fn inline_expired_deadline_is_none() {
        assert!(inline("a b", "b a", Instant::now()).is_none());
    }

    #[test]
    fn inline_length_limit_is_exact() {
        let at = "é".repeat(INLINE_MAX_CHARS);
        let over = "é".repeat(INLINE_MAX_CHARS + 1);
        assert!(inline(&at, "x", far()).is_some());
        assert!(inline("x", &at, far()).is_some());
        assert!(inline(&over, "x", far()).is_none());
        assert!(inline("x", &over, far()).is_none());
    }

    /// `n` lines of only four values, in an order of `seed`'s: every line
    /// matches a quarter of the other side's, the worst case for Myers.
    fn few_values_shuffled(n: usize, seed: u64) -> Vec<String> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                // A 64-bit LCG (Knuth's MMIX constants); the top bits vary most.
                x = x
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                ["a", "b", "c", "d"][(x >> 62) as usize].to_string()
            })
            .collect()
    }

    /// Both sides rebuild, in order, from the rows.
    fn rebuilds(d: &Diff, a: &[String], b: &[String]) -> bool {
        let left = d.rows.iter().filter_map(|r| r.left).map(|i| &a[i]);
        let right = d.rows.iter().filter_map(|r| r.right).map(|i| &b[i]);
        left.eq(a.iter()) && right.eq(b.iter())
    }

    #[test]
    fn worst_case_pair_finishes_within_the_deadline() {
        // Release is fast enough to finish 100,000 shuffled lines exactly
        // (0.78 s); 1,000,000 are measured approximate (3.03 s, see the
        // spec). Debug is much slower and stops at the deadline already with
        // 200,000, so it keeps that.
        let n = if cfg!(debug_assertions) {
            200_000
        } else {
            1_000_000
        };
        let (a, b) = (few_values_shuffled(n, 1), few_values_shuffled(n, 2));
        // That it stops at the deadline, approximate and still correct, is
        // checked with a short one: with `DIFF_TIME`, debug took 3.1 s,
        // too close to any bound on a busy machine.
        let short = Duration::from_millis(200);
        let t = Instant::now();
        let d = diff_lines(side(&a), side(&b), Instant::now() + short);
        let took = t.elapsed();
        assert!(took < short + Duration::from_secs(2), "took {took:?}");
        assert!(d.approximate);
        assert!(!d.identical());
        assert!(rebuilds(&d, &a, &b));
        // The real deadline is timed in release only, where the numbers
        // above were measured.
        if !cfg!(debug_assertions) {
            let t = Instant::now();
            let d = diff_lines(side(&a), side(&b), Instant::now() + DIFF_TIME);
            let took = t.elapsed();
            assert!(took < DIFF_TIME + Duration::from_secs(1), "took {took:?}");
            assert!(d.approximate);
            assert!(rebuilds(&d, &a, &b));
        }
    }

    #[test]
    fn million_short_lines_each_side() {
        let a: Vec<String> = (0..=MAX_LINES).map(|i| (i % 1000).to_string()).collect();
        let mut b = a.clone();
        b[MAX_LINES / 2] = "x".into();
        // Exactly `MAX_LINES`: all compared, nothing cut.
        let d = diff_lines(side(&a[..MAX_LINES]), side(&b[..MAX_LINES]), far());
        assert_eq!(d.horizon, None);
        assert_eq!((d.removed, d.added, d.changed), (0, 0, 1));
        assert_eq!(d.rows.len(), MAX_LINES);
        // One more: the last line is not compared, and the cut is said.
        let d = diff_lines(side(&a), side(&b), far());
        assert_eq!(d.horizon, Some((MAX_LINES, MAX_LINES)));
        assert_eq!(d.rows.len(), MAX_LINES);
        assert!(!d.identical());
        assert!(!d.approximate);
    }

    #[test]
    fn a_10_mib_line_on_both_sides() {
        let line = "word ".repeat(2 * 1024 * 1024);
        let mut other = line.clone();
        other.replace_range(line.len() - 3..line.len() - 2, "x");
        let (a, b) = (vec![line.clone(), "end".into()], vec![other, "end".into()]);
        let t = Instant::now();
        let d = diff_lines(side(&a), side(&b), far());
        // Too long for the word diff: the whole line stays marked.
        assert!(inline(&a[0], &b[0], far()).is_none());
        // The same line on both sides is equal.
        let same = diff_lines(side(&a), side(&a), far());
        let took = t.elapsed();
        assert_eq!((d.removed, d.added, d.changed), (0, 0, 1));
        assert_eq!(d.rows[0].kind, Kind::Changed);
        assert!(same.identical());
        assert!(took < Duration::from_secs(1), "took {took:?}");
    }

    #[test]
    fn crlf_vs_lf_whole_file() {
        let body: String = (0..1000).map(|i| format!("line {i}\n")).collect();
        let dos = body.replace('\n', "\r\n");
        let utf8 = crate::charset::Charset::Utf8;
        let a = crate::viewer::raw_lines(dos.as_bytes(), utf8, usize::MAX);
        let b = crate::viewer::raw_lines(body.as_bytes(), utf8, usize::MAX);
        let d = diff_lines(side(&a), side(&b), far());
        assert_eq!(d.only, Some(Only::LineEnds));
        assert_eq!((d.removed, d.added, d.changed), (0, 0, 1000));
        assert_eq!(d.hunks, [0]);
        assert!(!d.identical());
    }

    /// The process's peak resident memory (Linux), in KiB.
    fn peak_kib() -> Option<u64> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
        line.split_whitespace().nth(1)?.parse().ok()
    }

    /// Lowers the peak to what is resident now (Linux); `false` if it cannot.
    fn reset_peak() -> bool {
        std::fs::write("/proc/self/clear_refs", "5").is_ok()
    }

    /// Run in release: `cargo test --release compare_measure -- --ignored
    /// --nocapture`. Times and peak memory of the line diff, for the spec.
    #[test]
    #[ignore]
    fn compare_measure() {
        for n in [100_000, MAX_LINES] {
            let text = |i: usize| format!("{i:08} the quick brown fox jumps over the lazy dog");
            let a: Vec<String> = (0..n).map(text).collect();
            // A thousand lines changed here and there.
            let mut edited = a.clone();
            for k in 0..1000 {
                edited[k * (n / 1000) + 7] = format!("changed {k}");
            }
            let pairs = [
                ("identical", a.clone(), a.clone()),
                ("1000 changes", a.clone(), edited),
                (
                    "few values, shuffled",
                    few_values_shuffled(n, 1),
                    few_values_shuffled(n, 2),
                ),
            ];
            for (name, l, r) in &pairs {
                let reset = reset_peak();
                let before = peak_kib();
                let t = Instant::now();
                let d = diff_lines(side(l), side(r), Instant::now() + DIFF_TIME);
                let took = t.elapsed();
                let grew = match (reset, before, peak_kib()) {
                    (true, Some(b), Some(p)) => format!("{} MiB", p.saturating_sub(b) / 1024),
                    _ => "n/a".into(),
                };
                println!(
                    "{n} lines, {name}: {took:.2?}, peak +{grew}, approximate {}, rows {}",
                    d.approximate,
                    d.rows.len()
                );
            }
        }
    }

    /// Hands out at most 7 bytes per read and fails every other call once
    /// with `Interrupted`, to prove short and interrupted reads are handled.
    struct Choppy<'a> {
        data: &'a [u8],
        flip: bool,
    }
    impl Read for Choppy<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.flip = !self.flip;
            if self.flip {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let n = self.data.len().min(7).min(buf.len());
            buf[..n].copy_from_slice(&self.data[..n]);
            self.data = &self.data[n..];
            Ok(n)
        }
    }

    /// Sets `stop` once `after` bytes have been read.
    struct Tripwire<'a> {
        data: &'a [u8],
        after: usize,
        stop: &'a AtomicBool,
    }
    impl Read for Tripwire<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = self.data.len().min(buf.len());
            buf[..n].copy_from_slice(&self.data[..n]);
            self.data = &self.data[n..];
            self.after = self.after.saturating_sub(n);
            if self.after == 0 {
                self.stop.store(true, Ordering::Relaxed);
            }
            Ok(n)
        }
    }

    fn cmp(a: &[u8], b: &[u8]) -> Bytes {
        compare_bytes(&mut &*a, &mut &*b, &AtomicBool::new(false)).unwrap()
    }

    #[test]
    fn equal_bytes() {
        assert_eq!(cmp(b"", b""), Bytes::Equal { size: 0 });
        let a = vec![7u8; 3 * BLOCK];
        assert_eq!(
            cmp(&a, &a),
            Bytes::Equal {
                size: 3 * BLOCK as u64
            }
        );
        let a = vec![7u8; BLOCK + 5];
        assert_eq!(
            cmp(&a, &a),
            Bytes::Equal {
                size: BLOCK as u64 + 5
            }
        );
    }

    #[test]
    fn differs_at_first_byte_changed() {
        let a = vec![1u8; 100_000];
        let mut b = a.clone();
        b[70_000] = 2;
        b[90_000] = 3;
        assert_eq!(
            cmp(&a, &b),
            Bytes::Differ {
                at: 70_000,
                left: 100_000,
                right: 100_000
            }
        );
    }

    #[test]
    fn one_is_a_prefix_of_the_other() {
        let long = vec![5u8; 150_000];
        for n in [0, 10, BLOCK, 100_000] {
            let short = &long[..n];
            assert_eq!(
                cmp(short, &long),
                Bytes::Differ {
                    at: n as u64,
                    left: n as u64,
                    right: 150_000
                }
            );
            assert_eq!(
                cmp(&long, short),
                Bytes::Differ {
                    at: n as u64,
                    left: 150_000,
                    right: n as u64
                }
            );
        }
    }

    #[test]
    fn short_and_interrupted_reads_do_not_change_the_result() {
        let a: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut b = a.clone();
        b[BLOCK + 3] ^= 1;
        let stop = AtomicBool::new(false);
        let mut ca = Choppy {
            data: &a,
            flip: false,
        };
        let mut cb = Choppy {
            data: &b,
            flip: false,
        };
        assert_eq!(
            compare_bytes(&mut ca, &mut cb, &stop).unwrap(),
            Bytes::Differ {
                at: BLOCK as u64 + 3,
                left: 200_000,
                right: 200_000
            }
        );
        let (mut ca, mut cb) = (
            Choppy {
                data: &a,
                flip: false,
            },
            Choppy {
                data: &a,
                flip: false,
            },
        );
        assert_eq!(
            compare_bytes(&mut ca, &mut cb, &stop).unwrap(),
            Bytes::Equal { size: 200_000 }
        );
    }

    #[test]
    fn a_read_error_propagates() {
        struct Bad;
        impl Read for Bad {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::ErrorKind::PermissionDenied.into())
            }
        }
        let e = compare_bytes(&mut Bad, &mut &b"x"[..], &AtomicBool::new(false)).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn stop_flag_stops() {
        let a = vec![0u8; 3 * BLOCK];
        let stop = AtomicBool::new(true);
        assert_eq!(
            compare_bytes(&mut &a[..], &mut &a[..], &stop).unwrap(),
            Bytes::Stopped { at: 0 }
        );
    }

    #[test]
    fn stop_while_comparing_reports_the_offset_reached() {
        let a = vec![0u8; 4 * BLOCK];
        let stop = AtomicBool::new(false);
        // trips while the second block is read; checked before the third
        let mut ta = Tripwire {
            data: &a,
            after: BLOCK + 1,
            stop: &stop,
        };
        assert_eq!(
            compare_bytes(&mut ta, &mut &a[..], &stop).unwrap(),
            Bytes::Stopped {
                at: 2 * BLOCK as u64
            }
        );
    }

    #[test]
    fn stop_while_counting_after_a_difference_is_stopped() {
        let a = vec![0u8; 4 * BLOCK];
        let mut b = a.clone();
        b[0] = 1;
        let stop = AtomicBool::new(false);
        // the difference is in block 0; the left side trips the flag while
        // being counted, so the right side is never counted
        let mut ta = Tripwire {
            data: &a,
            after: 2 * BLOCK,
            stop: &stop,
        };
        assert_eq!(
            compare_bytes(&mut ta, &mut &b[..], &stop).unwrap(),
            Bytes::Stopped {
                at: 2 * BLOCK as u64
            }
        );
    }
}
