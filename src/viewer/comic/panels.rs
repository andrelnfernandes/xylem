//! The panels of a comic page, found by the gutters between them
//! (docs/plans/viewer-comics.md, stage 8): an XY cut. The page is looked at
//! small; its background is the colour most of its edge has; a band of rows,
//! or of columns, of that colour across a part of the page cuts it in two,
//! and each part is cut again, until none can be. What is left are the
//! panels, in the order they are read: from top to bottom, and from left to
//! right in a row of them, or from right to left in a manga ([`find_both`]
//! gives the two orders of the one cut).
//!
//! No AI and nothing learned: it fails on panels with no gutter around them,
//! on art that runs out of its panel, and on most pages bled to the edge. The
//! mouse picks a panel then.
//!
//! The page is hostile like the rest: the picture looked at is at most
//! [`SIDE`] pixels a side, the cut goes [`MAX_DEPTH`] deep, and a page gives
//! at most [`MAX_PANELS`].

/// A panel, from 0 to 1 of the page: left, top, right, bottom.
pub type Panel = (f64, f64, f64, f64);

/// The longest side of the page as it is looked at.
pub const SIDE: u32 = 600;

/// How deep the cut goes.
const MAX_DEPTH: u32 = 12;

/// The most panels of a page.
pub const MAX_PANELS: usize = 64;

/// How far, in each channel, a pixel may be from the background and still be
/// the background (paper is never quite white, nor a scan quite even).
const NEAR: u8 = 48;

/// The part of a row, or a column, that may be other than the background in
/// a gutter: a speck, a letter of the page number.
const SPECKS: f64 = 0.01;

/// The least part of the page a panel takes: less is a page number, a
/// signature, a speck.
const LEAST_AREA: f64 = 0.01;

/// The panels of the picture of `width` by `height` pixels in RGBA, in the
/// order they are read. None when it has no gutters to cut by: the whole page
/// is one panel, or what is on it cannot be told apart.
#[cfg(test)]
pub fn find(rgba: &[u8], width: u32, height: u32) -> Vec<Panel> {
    find_both(rgba, width, height).0
}

/// The panels of the page in the two orders a page is read in: from left to
/// right in a row of them, and from right to left (a manga). One cut gives
/// both: each panel keeps the way the cut took to it, and the second order
/// takes the parts of each cut in columns the other way round.
pub fn find_both(rgba: &[u8], width: u32, height: u32) -> (Vec<Panel>, Vec<Panel>) {
    let none = || (Vec::new(), Vec::new());
    let (w, h) = (width as usize, height as usize);
    if w < 8 || h < 8 || rgba.len() < w * h * 4 {
        return none();
    }
    let Some(bg) = background(rgba, w, h) else {
        return none();
    };
    // Which pixels are of the background, one byte each.
    let empty: Vec<bool> = rgba[..w * h * 4]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            // Transparent is the background too.
            p[3] < 128 || (0..3).all(|c| p[c].abs_diff(bg[c]) <= NEAR)
        })
        .collect();
    let page = Page {
        empty: &empty,
        w,
        // Thin gutters, between strips, are 2 pixels of the page looked at.
        gutter: (w.max(h) / 300).max(2),
    };
    let mut found = Vec::new();
    page.cut(Region::new(0, 0, w, h), 0, &mut Vec::new(), &mut found);
    let area = (w * h) as f64;
    let mut kept: Vec<(Panel, Vec<Step>)> = found
        .into_iter()
        .filter(|(r, _)| (r.w * r.h) as f64 >= area * LEAST_AREA)
        .map(|(r, way)| {
            let panel = (
                r.x as f64 / w as f64,
                r.y as f64 / h as f64,
                (r.x + r.w) as f64 / w as f64,
                (r.y + r.h) as f64 / h as f64,
            );
            (panel, way)
        })
        .take(MAX_PANELS)
        .collect();
    // One panel: the page itself, or what could not be cut; nothing to go
    // from panel to panel by.
    if kept.len() < 2 {
        return none();
    }
    let ltr = kept.iter().map(|(p, _)| *p).collect();
    // The other order: each cut in columns read the other way round.
    let backward = |way: &[Step]| -> Vec<usize> {
        way.iter()
            .map(|s| if s.across { s.at } else { s.of - 1 - s.at })
            .collect()
    };
    kept.sort_by_key(|(_, way)| backward(way));
    let rtl = kept.into_iter().map(|(p, _)| p).collect();
    (ltr, rtl)
}

/// One cut on the way to a panel: in rows (`across`) or in columns, and
/// which of how many parts it went into.
#[derive(Debug, Clone, Copy)]
struct Step {
    across: bool,
    at: usize,
    of: usize,
}

/// The colour most of the edge of the page has, in steps of 32 a channel;
/// none when no colour has a third of it (art bled to the edges).
fn background(rgba: &[u8], w: usize, h: usize) -> Option<[u8; 3]> {
    let mut counts = std::collections::HashMap::<[u8; 3], (usize, [usize; 3])>::new();
    let mut total = 0;
    let mut add = |x: usize, y: usize| {
        let at = (y * w + x) * 4;
        let p = &rgba[at..at + 4];
        let key = [p[0] / 32, p[1] / 32, p[2] / 32];
        let entry = counts.entry(key).or_default();
        entry.0 += 1;
        for (sum, value) in entry.1.iter_mut().zip(p) {
            *sum += usize::from(*value);
        }
        total += 1;
    };
    for x in 0..w {
        add(x, 0);
        add(x, h - 1);
    }
    for y in 1..h - 1 {
        add(0, y);
        add(w - 1, y);
    }
    let (count, sums) = counts.into_values().max_by_key(|(n, _)| *n)?;
    // The mean of that colour, not the step it fell in.
    (count * 3 >= total).then(|| sums.map(|s| (s / count) as u8))
}

/// A part of the page, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Region {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

impl Region {
    fn new(x: usize, y: usize, w: usize, h: usize) -> Self {
        Region { x, y, w, h }
    }
}

/// The page as it is cut: which pixels are background, its width, and how
/// wide a band of background must be to be a gutter.
struct Page<'a> {
    empty: &'a [bool],
    w: usize,
    gutter: usize,
}

impl Page<'_> {
    /// Cuts `r` by its gutters, rows first, adding the panels to `found`,
    /// each with the way the cut took to it (`way`, the cuts above it).
    fn cut(
        &self,
        r: Region,
        depth: u32,
        way: &mut Vec<Step>,
        found: &mut Vec<(Region, Vec<Step>)>,
    ) {
        if found.len() >= MAX_PANELS {
            return;
        }
        let Some(r) = self.trim(r) else { return };
        if depth < MAX_DEPTH {
            for across in [true, false] {
                let parts = self.split(r, across);
                if parts.len() > 1 {
                    let of = parts.len();
                    for (at, part) in parts.into_iter().enumerate() {
                        way.push(Step { across, at, of });
                        self.cut(part, depth + 1, way, found);
                        way.pop();
                    }
                    return;
                }
            }
        }
        found.push((r, way.clone()));
    }

    /// Whether line `i` of `r` is of the background: row `i` when `across`,
    /// column `i` when not, with a few specks allowed.
    fn line_empty(&self, r: Region, i: usize, across: bool) -> bool {
        let (len, specks) = if across { (r.w, r.w) } else { (r.h, r.h) };
        let allowed = (specks as f64 * SPECKS) as usize;
        let mut other = 0;
        for j in 0..len {
            let (x, y) = if across {
                (r.x + j, r.y + i)
            } else {
                (r.x + i, r.y + j)
            };
            if !self.empty[y * self.w + x] {
                other += 1;
                if other > allowed {
                    return false;
                }
            }
        }
        true
    }

    /// `r` without the background around what is in it; none if it is all
    /// background.
    fn trim(&self, r: Region) -> Option<Region> {
        let rows: Vec<bool> = (0..r.h).map(|i| self.line_empty(r, i, true)).collect();
        let top = rows.iter().position(|e| !e)?;
        let bottom = rows.iter().rposition(|e| !e)?;
        let cols: Vec<bool> = (0..r.w).map(|i| self.line_empty(r, i, false)).collect();
        let left = cols.iter().position(|e| !e)?;
        let right = cols.iter().rposition(|e| !e)?;
        Some(Region::new(
            r.x + left,
            r.y + top,
            right - left + 1,
            bottom - top + 1,
        ))
    }

    /// The parts of `r` between its gutters: bands of rows when `across`,
    /// of columns when not. One part when it has none.
    fn split(&self, r: Region, across: bool) -> Vec<Region> {
        let len = if across { r.h } else { r.w };
        let empty: Vec<bool> = (0..len).map(|i| self.line_empty(r, i, across)).collect();
        let mut parts = Vec::new();
        let (mut start, mut i) = (0, 0);
        while i < len {
            if empty[i] {
                let run = empty[i..].iter().take_while(|e| **e).count();
                if run >= self.gutter && i > start {
                    parts.push((start, i));
                    start = i + run;
                }
                i += run;
            } else {
                i += 1;
            }
        }
        if start < len {
            parts.push((start, len));
        }
        parts
            .into_iter()
            .map(|(a, b)| {
                if across {
                    Region::new(r.x, r.y + a, r.w, b - a)
                } else {
                    Region::new(r.x + a, r.y, b - a, r.h)
                }
            })
            .collect()
    }
}

/// The parts of a grid: the keys `2`, `4`, `6` and `8`, for the pages
/// whose panels are not found. Rows and columns for each.
pub fn grid_shape(n: u8) -> Option<(u32, u32)> {
    match n {
        2 => Some((2, 1)),
        4 => Some((2, 2)),
        6 => Some((3, 2)),
        8 => Some((4, 2)),
        _ => None,
    }
}

/// How far each part of a grid reaches into its neighbors, as a share of
/// the page: what an even cut leaves at its edge (half a balloon) shows
/// whole in the next part.
pub const OVERLAP: f64 = 0.05;

/// The parts of a page cut into a grid of `rows` by `cols`, in the order
/// they are read (row by row, left to right, or right to left with `rtl`),
/// each reaching [`OVERLAP`]
/// into its neighbors; the page goes from `x0` to `x1` across the picture
/// (two pages side by side are one picture), from 0 to 1 down it.
pub fn grid(rows: u32, cols: u32, x0: f64, x1: f64, rtl: bool) -> Vec<(f64, f64, f64, f64)> {
    let (rows, cols) = (rows.max(1), cols.max(1));
    let width = x1 - x0;
    let mut parts = Vec::new();
    for r in 0..rows {
        let top = (f64::from(r) / f64::from(rows) - OVERLAP).max(0.0);
        let bottom = (f64::from(r + 1) / f64::from(rows) + OVERLAP).min(1.0);
        for i in 0..cols {
            let c = if rtl { cols - 1 - i } else { i };
            let left = (f64::from(c) / f64::from(cols) - OVERLAP).max(0.0);
            let right = (f64::from(c + 1) / f64::from(cols) + OVERLAP).min(1.0);
            parts.push((x0 + left * width, top, x0 + right * width, bottom));
        }
    }
    parts
}

#[cfg(test)]
pub(crate) mod tests {

    #[test]
    fn a_grid_cuts_the_page_in_the_order_it_is_read_with_some_overlap() {
        assert_eq!(grid_shape(6), Some((3, 2)));
        assert_eq!(grid_shape(3), None);
        let two = grid(2, 1, 0.0, 1.0, false);
        assert_eq!(two, vec![(0.0, 0.0, 1.0, 0.55), (0.0, 0.45, 1.0, 1.0)]);
        let four = grid(2, 2, 0.0, 1.0, false);
        // Row by row, left to right.
        assert!(four[0].0 == 0.0 && four[1].0 > 0.4 && four[2].1 > 0.4);
        // On the right page of two: within it.
        for part in grid(4, 2, 0.5, 1.0, false) {
            assert!(part.0 >= 0.5 && part.2 <= 1.0 && part.0 < part.2 && part.1 < part.3);
        }
        assert_eq!(grid(4, 2, 0.0, 1.0, false).len(), 8);
    }
    use super::*;

    /// A page of `w` by `h` on `paper`, with `panels` (in its pixels) drawn
    /// in `ink` with a darker border.
    pub(crate) fn page(
        w: usize,
        h: usize,
        paper: [u8; 3],
        panels: &[(usize, usize, usize, usize)],
    ) -> Vec<u8> {
        let mut rgba = Vec::with_capacity(w * h * 4);
        for _ in 0..w * h {
            rgba.extend_from_slice(&[paper[0], paper[1], paper[2], 255]);
        }
        for (n, &(x, y, pw, ph)) in panels.iter().enumerate() {
            for yy in y..y + ph {
                for xx in x..x + pw {
                    let edge = xx == x || yy == y || xx == x + pw - 1 || yy == y + ph - 1;
                    let ink = if edge {
                        [20, 20, 20]
                    } else {
                        // Art of its own colour, never the paper's.
                        [100 + (n * 13 % 100) as u8, 60, 90]
                    };
                    let at = (yy * w + xx) * 4;
                    rgba[at..at + 3].copy_from_slice(&ink);
                }
            }
        }
        rgba
    }

    fn near(a: Panel, b: Panel) -> bool {
        [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
            .iter()
            .all(|(x, y)| (x - y).abs() < 0.02)
    }

    #[test]
    fn a_grid_of_panels_is_found_in_the_order_it_is_read() {
        // Two rows: two panels, then one wide one.
        let rgba = page(
            200,
            300,
            [250, 250, 245],
            &[(10, 10, 85, 130), (105, 10, 85, 130), (10, 155, 180, 135)],
        );
        let panels = find(&rgba, 200, 300);
        assert_eq!(panels.len(), 3, "{panels:?}");
        assert!(near(panels[0], (0.05, 0.033, 0.475, 0.467)), "{panels:?}");
        assert!(near(panels[1], (0.525, 0.033, 0.95, 0.467)), "{panels:?}");
        assert!(near(panels[2], (0.05, 0.517, 0.95, 0.967)), "{panels:?}");
    }

    #[test]
    fn black_gutters_and_a_page_number_are_told_apart() {
        let mut rgba = page(
            200,
            300,
            [5, 5, 5],
            &[(10, 10, 180, 120), (10, 150, 180, 120)],
        );
        // The page number: a speck below the panels, left out.
        for y in 285..290 {
            for x in 98..102 {
                rgba[(y * 200 + x) * 4..(y * 200 + x) * 4 + 3].copy_from_slice(&[200, 200, 200]);
            }
        }
        let panels = find(&rgba, 200, 300);
        assert_eq!(panels.len(), 2, "{panels:?}");
        assert!(panels[0].3 < panels[1].1, "top to bottom: {panels:?}");
    }

    #[test]
    fn a_page_with_no_gutters_has_no_panels() {
        // Art bled to every edge.
        let rgba = page(100, 150, [250, 250, 250], &[(0, 0, 100, 150)]);
        assert!(find(&rgba, 100, 150).is_empty());
        // One panel on paper: the whole page, nothing to go by.
        let rgba = page(100, 150, [250, 250, 250], &[(2, 2, 96, 146)]);
        assert!(find(&rgba, 100, 150).is_empty());
        // A blank page, and a picture too small or too short of pixels.
        let rgba = page(100, 150, [250, 250, 250], &[]);
        assert!(find(&rgba, 100, 150).is_empty());
        assert!(find(&rgba, 4, 4).is_empty());
        assert!(find(&rgba[..10], 100, 150).is_empty());
    }

    #[test]
    fn a_page_of_many_small_panels_gives_no_more_than_the_limit() {
        // 20 by 20 panels of 8 pixels with gutters of 2: 400 of them.
        let mut panels = Vec::new();
        for row in 0..20 {
            for col in 0..20 {
                panels.push((2 + col * 10, 2 + row * 10, 8, 8));
            }
        }
        let rgba = page(202, 202, [255, 255, 255], &panels);
        // Each is under the least area: none is kept, and the cut ends.
        assert!(find(&rgba, 202, 202).len() <= MAX_PANELS);
    }

    #[test]
    fn a_manga_reads_the_panels_of_a_row_from_right_to_left() {
        let paper = [250, 250, 245];
        // A wide panel on top, then two side by side, then two more.
        let rgba = page(
            200,
            300,
            paper,
            &[
                (10, 10, 180, 80),
                (10, 105, 85, 80),
                (105, 105, 85, 80),
                (10, 200, 85, 80),
                (105, 200, 85, 80),
            ],
        );
        let (ltr, rtl) = find_both(&rgba, 200, 300);
        // The half of the page each panel starts in.
        let half = |p: &Panel| (p.0 * 2.0).floor() as i32;
        assert_eq!(ltr.iter().map(half).collect::<Vec<_>>(), [0, 0, 1, 0, 1]);
        assert_eq!(rtl.iter().map(half).collect::<Vec<_>>(), [0, 1, 0, 1, 0]);
        assert_eq!((ltr[1], ltr[2]), (rtl[2], rtl[1]));
        // The grid too: row by row, from the right.
        let parts = grid(2, 2, 0.0, 1.0, true);
        assert!(parts[0].0 > parts[1].0 && parts[2].0 > parts[3].0);
        assert!(parts[1].1 < parts[2].1);
    }

    proptest::proptest! {
        /// The two orders have the same panels.
        #[test]
        fn both_orders_have_the_same_panels(
            w in 8u32..40,
            h in 8u32..40,
            seed in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..6400),
        ) {
            let len = (w * h * 4) as usize;
            let rgba: Vec<u8> = (0..len).map(|i| seed.get(i % seed.len().max(1)).copied().unwrap_or(0)).collect();
            let (ltr, rtl) = find_both(&rgba, w, h);
            let key = |p: &Panel| [p.0, p.1, p.2, p.3].map(f64::to_bits);
            let mut a: Vec<_> = ltr.iter().map(key).collect();
            let mut b: Vec<_> = rtl.iter().map(key).collect();
            a.sort_unstable();
            b.sort_unstable();
            proptest::prop_assert_eq!(a, b);
        }

        #[test]
        fn any_picture_gives_panels_inside_the_page(
            w in 1u32..40,
            h in 1u32..40,
            seed in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..6400),
        ) {
            let len = (w * h * 4) as usize;
            let rgba: Vec<u8> = (0..len).map(|i| seed.get(i % seed.len().max(1)).copied().unwrap_or(0)).collect();
            for p in find(&rgba, w, h) {
                proptest::prop_assert!(0.0 <= p.0 && p.0 < p.2 && p.2 <= 1.0);
                proptest::prop_assert!(0.0 <= p.1 && p.1 < p.3 && p.3 <= 1.0);
            }
        }
    }
}
