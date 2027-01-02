//! Pictures in characters finer than the half block
//! (docs/plans/terminal-graphics-plan.md): sextants, two columns by three
//! rows of little blocks to a cell, and octants, two by four.
//!
//! A cell still has only two colors, its character's and the one behind it.
//! So the little blocks of a cell are split in two groups, the split that
//! leaves the least error, and each group is drawn in the mean of its
//! colors. A half block has two pixels and two colors, and is exact; an
//! octant has eight pixels and the same two colors: shapes come out finer,
//! and colors coarser.
//!
//! No terminal can be asked whether it draws these characters. Where it
//! does not, they come from the font, which may not have them, or leaves
//! gaps between the cells. That is why they are an option
//! (`blocks = "sextants"` or `"octants"`), and half blocks the default.

use std::sync::{Arc, Mutex};

use crate::viewer::image::{Part, Picture, level, light};

/// How many little blocks a cell is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Grid {
    /// One column by two rows: `▀`. The colors are exact.
    #[default]
    Half,
    /// Two columns by three rows (Unicode 13).
    Sextant,
    /// Two columns by four rows (Unicode 16).
    Octant,
}

impl Grid {
    /// The rows of little blocks of a cell.
    fn rows(self) -> usize {
        match self {
            Grid::Half => 2,
            Grid::Sextant => 3,
            Grid::Octant => 4,
        }
    }
}

/// The character with the little blocks of `mask` filled: bit 0 is the one
/// at the top left, bit 1 the one at its right, bit 2 the first of the
/// second row, and so on. Unicode numbers the blocks of a sextant the same
/// way, and leaves out of its sextants the four shapes that were characters
/// already (nothing, everything, each half).
pub(super) fn sextant(mask: u8) -> char {
    match mask & 63 {
        0 => ' ',
        63 => '\u{2588}',
        21 => '\u{258C}',
        42 => '\u{2590}',
        m => {
            let before = u32::from(m > 21) + u32::from(m > 42);
            char::from_u32(0x1FB00 + u32::from(m) - 1 - before).unwrap_or(' ')
        }
    }
}

/// The shapes of two by four little blocks that are not among the octants
/// of Unicode, for being characters of their own: the mask and the
/// character, in order of the mask.
const NOT_OCTANTS: [(u8, char); 26] = [
    (0, ' '),
    (1, '\u{1CEA8}'),
    (2, '\u{1CEAB}'),
    (3, '\u{1FB82}'),
    (5, '\u{2598}'),
    (10, '\u{259D}'),
    (15, '\u{2580}'),
    (20, '\u{1FBE6}'),
    (40, '\u{1FBE7}'),
    (63, '\u{1FB85}'),
    (64, '\u{1CEA3}'),
    (80, '\u{2596}'),
    (85, '\u{258C}'),
    (90, '\u{259E}'),
    (95, '\u{259B}'),
    (128, '\u{1CEA0}'),
    (160, '\u{2597}'),
    (165, '\u{259A}'),
    (170, '\u{2590}'),
    (175, '\u{259C}'),
    (192, '\u{2582}'),
    (240, '\u{2584}'),
    (245, '\u{2599}'),
    (250, '\u{259F}'),
    (252, '\u{2586}'),
    (255, '\u{2588}'),
];

/// As [`sextant`], for two by four little blocks: the octants of Unicode 16
/// go in the order of their masks, from U+1CD00, without the shapes of
/// [`NOT_OCTANTS`].
pub(super) fn octant(mask: u8) -> char {
    match NOT_OCTANTS.binary_search_by_key(&mask, |(m, _)| *m) {
        Ok(at) => NOT_OCTANTS[at].1,
        // `before` of those shapes have a lower mask.
        Err(before) => char::from_u32(0x1CD00 + u32::from(mask) - before as u32).unwrap_or(' '),
    }
}

/// A cell: its character, the color of the blocks filled and the color
/// behind them.
pub type Tile = (char, [u8; 3], [u8; 3]);

/// A picture in the cells of a frame.
#[derive(Debug, PartialEq, Eq)]
pub struct Mosaic {
    /// The first cell, from the corner of the frame, and the cells taken.
    pub x: u16,
    pub y: u16,
    pub cols: u16,
    pub rows: u16,
    /// `cols` by `rows` cells; `None` where the picture is transparent.
    tiles: Vec<Option<Tile>>,
}

impl Mosaic {
    pub fn tile(&self, col: u16, row: u16) -> Option<Tile> {
        self.tiles[usize::from(row) * usize::from(self.cols) + usize::from(col)]
    }
}

/// Colors this close, in levels of a channel, are drawn as one.
const SAME: u8 = 8;

/// The cell for `samples`, the colors of its little blocks row by row
/// (`None`: nothing there), over `bg`. `None` when there is nothing at all.
fn tile(samples: &[Option<[u8; 3]>], grid: Grid, bg: [u8; 3]) -> Option<Tile> {
    if samples.iter().all(Option::is_none) {
        return None;
    }
    let colors: Vec<[u8; 3]> = samples.iter().map(|s| s.unwrap_or(bg)).collect();
    let n = colors.len();
    // The mean of some of them, of their light.
    let mean = |mask: u32| -> [u8; 3] {
        let mut sum = [0u64; 3];
        let mut count = 0u64;
        for (i, c) in colors.iter().enumerate() {
            if mask >> i & 1 == 1 {
                for ch in 0..3 {
                    sum[ch] += u64::from(light(c[ch]));
                }
                count += 1;
            }
        }
        sum.map(|s| level(((s + count / 2) / count.max(1)) as u32))
    };
    let all = (1u32 << n) - 1;
    let spread = (0..3).any(|ch| {
        let (low, high) = colors.iter().fold((255u8, 0u8), |(low, high), c| {
            (low.min(c[ch]), high.max(c[ch]))
        });
        high - low > SAME
    });
    if !spread {
        return Some((' ', bg, mean(all)));
    }
    // Every way to split them in two, but for which group is which: the last
    // block is always of the group behind. The error of a split is what is
    // left of the squares of its colors once the mean of each group is taken
    // out, so the best one has the largest sum of |sum|^2 / count.
    let mut best = (0u32, -1.0f64);
    for mask in 1..1u32 << (n - 1) {
        let mut sums = [[0f64; 3]; 2];
        let mut counts = [0f64; 2];
        for (i, c) in colors.iter().enumerate() {
            let group = (mask >> i & 1) as usize;
            for ch in 0..3 {
                sums[group][ch] += f64::from(c[ch]);
            }
            counts[group] += 1.0;
        }
        let score: f64 = (0..2)
            .map(|g| sums[g].iter().map(|s| s * s).sum::<f64>() / counts[g])
            .sum();
        if score > best.1 {
            best = (mask, score);
        }
    }
    let mask = best.0;
    let character = match grid {
        Grid::Octant => octant(mask as u8),
        _ => sextant(mask as u8),
    };
    Some((character, mean(mask), mean(all & !mask)))
}

/// The mosaic made last: a frame is drawn many times with the same picture.
type Kept = (u64, Part, (u32, u32), (u16, u16), [u8; 3], Grid);
static LAST: Mutex<Option<(Kept, Arc<Mosaic>)>> = Mutex::new(None);

/// The part `part` of `picture` in a frame of `cols` by `rows` cells, in
/// sextants or octants, over `bg`: what half blocks would show in `out`
/// pixels (two to a cell, one over the other), here with twice the columns
/// and, a cell, three or four rows of little blocks.
pub fn mosaic(
    picture: &Picture,
    (cols, rows): (u16, u16),
    bg: [u8; 3],
    part: Part,
    out: (u32, u32),
    grid: Grid,
) -> Arc<Mosaic> {
    let key = (picture.serial(), part, out, (cols, rows), bg, grid);
    if let Ok(last) = LAST.lock()
        && let Some((kept, mosaic)) = &*last
        && *kept == key
    {
        return mosaic.clone();
    }
    let made = Arc::new(make(picture, (cols, rows), bg, part, out, grid));
    if let Ok(mut last) = LAST.lock() {
        *last = Some((key, made.clone()));
    }
    made
}

fn make(
    picture: &Picture,
    (cols, rows): (u16, u16),
    bg: [u8; 3],
    part: Part,
    out: (u32, u32),
    grid: Grid,
) -> Mosaic {
    // The cells, as half blocks take them.
    let (w, h) = (out.0.min(u32::from(cols)), out.1.min(u32::from(rows) * 2));
    let cell_rows = h.div_ceil(2);
    let per = grid.rows();
    // Two little blocks a column; a row of half blocks is half a cell.
    let (sw, sh) = (w as usize * 2, h as usize * per / 2);
    let rgba = picture.sample(part, (sw as u32, sh as u32));
    let at = |x: usize, y: usize| -> Option<[u8; 3]> {
        if y >= sh {
            return None;
        }
        let p = &rgba[(y * sw + x) * 4..(y * sw + x) * 4 + 4];
        let a = u32::from(p[3]);
        (a > 0).then(|| {
            [0, 1, 2]
                .map(|c| ((u32::from(p[c]) * a + u32::from(bg[c]) * (255 - a) + 127) / 255) as u8)
        })
    };
    let mut tiles = Vec::with_capacity(w as usize * cell_rows as usize);
    let mut samples = Vec::with_capacity(per * 2);
    for row in 0..cell_rows as usize {
        for col in 0..w as usize {
            samples.clear();
            for y in 0..per {
                samples.push(at(col * 2, row * per + y));
                samples.push(at(col * 2 + 1, row * per + y));
            }
            tiles.push(tile(&samples, grid, bg));
        }
    }
    Mosaic {
        x: ((u32::from(cols) - w) / 2) as u16,
        y: ((u32::from(rows) - cell_rows) / 2) as u16,
        cols: w as u16,
        rows: cell_rows as u16,
        tiles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::image::{self as pictures, Format};

    /// The character of each mask, from the names of Unicode 16.0 (made on
    /// 2027-01-01 from `BLOCK SEXTANT-…` and `BLOCK OCTANT-…`, whose digits
    /// are the blocks filled, and the 26 and 4 shapes that have names of
    /// their own).
    const SEXTANTS: &str = "\u{20}\u{1FB00}\u{1FB01}\u{1FB02}\u{1FB03}\u{1FB04}\u{1FB05}\u{1FB06}\u{1FB07}\u{1FB08}\u{1FB09}\u{1FB0A}\u{1FB0B}\u{1FB0C}\u{1FB0D}\u{1FB0E}\u{1FB0F}\u{1FB10}\u{1FB11}\u{1FB12}\u{1FB13}\u{258C}\u{1FB14}\u{1FB15}\u{1FB16}\u{1FB17}\u{1FB18}\u{1FB19}\u{1FB1A}\u{1FB1B}\u{1FB1C}\u{1FB1D}\u{1FB1E}\u{1FB1F}\u{1FB20}\u{1FB21}\u{1FB22}\u{1FB23}\u{1FB24}\u{1FB25}\u{1FB26}\u{1FB27}\u{2590}\u{1FB28}\u{1FB29}\u{1FB2A}\u{1FB2B}\u{1FB2C}\u{1FB2D}\u{1FB2E}\u{1FB2F}\u{1FB30}\u{1FB31}\u{1FB32}\u{1FB33}\u{1FB34}\u{1FB35}\u{1FB36}\u{1FB37}\u{1FB38}\u{1FB39}\u{1FB3A}\u{1FB3B}\u{2588}";
    const OCTANTS: &str = "\u{20}\u{1CEA8}\u{1CEAB}\u{1FB82}\u{1CD00}\u{2598}\u{1CD01}\u{1CD02}\u{1CD03}\u{1CD04}\u{259D}\u{1CD05}\u{1CD06}\u{1CD07}\u{1CD08}\u{2580}\u{1CD09}\u{1CD0A}\u{1CD0B}\u{1CD0C}\u{1FBE6}\u{1CD0D}\u{1CD0E}\u{1CD0F}\u{1CD10}\u{1CD11}\u{1CD12}\u{1CD13}\u{1CD14}\u{1CD15}\u{1CD16}\u{1CD17}\u{1CD18}\u{1CD19}\u{1CD1A}\u{1CD1B}\u{1CD1C}\u{1CD1D}\u{1CD1E}\u{1CD1F}\u{1FBE7}\u{1CD20}\u{1CD21}\u{1CD22}\u{1CD23}\u{1CD24}\u{1CD25}\u{1CD26}\u{1CD27}\u{1CD28}\u{1CD29}\u{1CD2A}\u{1CD2B}\u{1CD2C}\u{1CD2D}\u{1CD2E}\u{1CD2F}\u{1CD30}\u{1CD31}\u{1CD32}\u{1CD33}\u{1CD34}\u{1CD35}\u{1FB85}\u{1CEA3}\u{1CD36}\u{1CD37}\u{1CD38}\u{1CD39}\u{1CD3A}\u{1CD3B}\u{1CD3C}\u{1CD3D}\u{1CD3E}\u{1CD3F}\u{1CD40}\u{1CD41}\u{1CD42}\u{1CD43}\u{1CD44}\u{2596}\u{1CD45}\u{1CD46}\u{1CD47}\u{1CD48}\u{258C}\u{1CD49}\u{1CD4A}\u{1CD4B}\u{1CD4C}\u{259E}\u{1CD4D}\u{1CD4E}\u{1CD4F}\u{1CD50}\u{259B}\u{1CD51}\u{1CD52}\u{1CD53}\u{1CD54}\u{1CD55}\u{1CD56}\u{1CD57}\u{1CD58}\u{1CD59}\u{1CD5A}\u{1CD5B}\u{1CD5C}\u{1CD5D}\u{1CD5E}\u{1CD5F}\u{1CD60}\u{1CD61}\u{1CD62}\u{1CD63}\u{1CD64}\u{1CD65}\u{1CD66}\u{1CD67}\u{1CD68}\u{1CD69}\u{1CD6A}\u{1CD6B}\u{1CD6C}\u{1CD6D}\u{1CD6E}\u{1CD6F}\u{1CD70}\u{1CEA0}\u{1CD71}\u{1CD72}\u{1CD73}\u{1CD74}\u{1CD75}\u{1CD76}\u{1CD77}\u{1CD78}\u{1CD79}\u{1CD7A}\u{1CD7B}\u{1CD7C}\u{1CD7D}\u{1CD7E}\u{1CD7F}\u{1CD80}\u{1CD81}\u{1CD82}\u{1CD83}\u{1CD84}\u{1CD85}\u{1CD86}\u{1CD87}\u{1CD88}\u{1CD89}\u{1CD8A}\u{1CD8B}\u{1CD8C}\u{1CD8D}\u{1CD8E}\u{1CD8F}\u{2597}\u{1CD90}\u{1CD91}\u{1CD92}\u{1CD93}\u{259A}\u{1CD94}\u{1CD95}\u{1CD96}\u{1CD97}\u{2590}\u{1CD98}\u{1CD99}\u{1CD9A}\u{1CD9B}\u{259C}\u{1CD9C}\u{1CD9D}\u{1CD9E}\u{1CD9F}\u{1CDA0}\u{1CDA1}\u{1CDA2}\u{1CDA3}\u{1CDA4}\u{1CDA5}\u{1CDA6}\u{1CDA7}\u{1CDA8}\u{1CDA9}\u{1CDAA}\u{1CDAB}\u{2582}\u{1CDAC}\u{1CDAD}\u{1CDAE}\u{1CDAF}\u{1CDB0}\u{1CDB1}\u{1CDB2}\u{1CDB3}\u{1CDB4}\u{1CDB5}\u{1CDB6}\u{1CDB7}\u{1CDB8}\u{1CDB9}\u{1CDBA}\u{1CDBB}\u{1CDBC}\u{1CDBD}\u{1CDBE}\u{1CDBF}\u{1CDC0}\u{1CDC1}\u{1CDC2}\u{1CDC3}\u{1CDC4}\u{1CDC5}\u{1CDC6}\u{1CDC7}\u{1CDC8}\u{1CDC9}\u{1CDCA}\u{1CDCB}\u{1CDCC}\u{1CDCD}\u{1CDCE}\u{1CDCF}\u{1CDD0}\u{1CDD1}\u{1CDD2}\u{1CDD3}\u{1CDD4}\u{1CDD5}\u{1CDD6}\u{1CDD7}\u{1CDD8}\u{1CDD9}\u{1CDDA}\u{2584}\u{1CDDB}\u{1CDDC}\u{1CDDD}\u{1CDDE}\u{2599}\u{1CDDF}\u{1CDE0}\u{1CDE1}\u{1CDE2}\u{259F}\u{1CDE3}\u{2586}\u{1CDE4}\u{1CDE5}\u{2588}";

    #[test]
    fn every_mask_has_the_character_unicode_gives_it() {
        let sextants: Vec<char> = SEXTANTS.chars().collect();
        assert_eq!(sextants.len(), 64);
        for mask in 0..64u8 {
            assert_eq!(sextant(mask), sextants[usize::from(mask)], "sextant {mask}");
        }
        let octants: Vec<char> = OCTANTS.chars().collect();
        assert_eq!(octants.len(), 256);
        for mask in 0..=255u8 {
            assert_eq!(octant(mask), octants[usize::from(mask)], "octant {mask}");
        }
        assert!(NOT_OCTANTS.windows(2).all(|w| w[0].0 < w[1].0));
        // None twice.
        let mut seen = std::collections::HashSet::new();
        assert!(octants.iter().all(|c| seen.insert(*c)));
    }

    const BLACK: [u8; 3] = [0, 0, 0];
    const WHITE: [u8; 3] = [255, 255, 255];
    const RED: [u8; 3] = [255, 0, 0];

    #[test]
    fn a_cell_of_two_colors_is_their_shape_in_those_colors() {
        // The left column white, the right black: the left half.
        let halves: Vec<_> = (0..8)
            .map(|i| Some(if i % 2 == 0 { WHITE } else { BLACK }))
            .collect();
        assert_eq!(
            tile(&halves, Grid::Octant, BLACK),
            Some(('\u{258C}', WHITE, BLACK))
        );
        assert_eq!(
            tile(&halves[..6], Grid::Sextant, BLACK),
            Some(('\u{258C}', WHITE, BLACK))
        );
        // One block red at the top right: the last block is of the group
        // behind, so the red one is the character.
        let mut one = vec![Some(BLACK); 8];
        one[1] = Some(RED);
        assert_eq!(
            tile(&one, Grid::Octant, BLACK),
            Some(('\u{1CEAB}', RED, BLACK))
        );
        // The last block alone of its color: the other seven are the
        // character.
        let mut last = vec![Some(BLACK); 8];
        last[7] = Some(RED);
        assert_eq!(
            tile(&last, Grid::Octant, BLACK),
            Some((octant(127), BLACK, RED))
        );
        // One color: nothing to draw but the color behind.
        assert_eq!(
            tile(&[Some(RED); 6], Grid::Sextant, BLACK),
            Some((' ', BLACK, RED))
        );
        // Nothing there: the cell is left alone. Part of it: over `bg`.
        assert_eq!(tile(&[None; 8], Grid::Octant, WHITE), None);
        let mut part = vec![None; 8];
        part[0] = Some(BLACK);
        assert_eq!(
            tile(&part, Grid::Octant, WHITE),
            Some(('\u{1CEA8}', BLACK, WHITE))
        );
    }

    #[test]
    fn three_colors_in_a_cell_take_the_split_with_the_least_error() {
        // Black, black, dark gray, dark gray, white, white, white, white:
        // the grays go with the black.
        let gray = [40u8; 3];
        let cell = [BLACK, BLACK, gray, gray, WHITE, WHITE, WHITE, WHITE].map(Some);
        let (character, front, behind) = tile(&cell, Grid::Octant, BLACK).unwrap();
        assert_eq!((character, behind), ('\u{2580}', WHITE));
        assert!(front[0] > 0 && front[0] < 40, "{front:?}");
    }

    #[test]
    fn a_picture_in_octants_has_twice_the_columns_and_rows_of_half_blocks() {
        // 4 by 4 pixels, each its own black or white, in 2 cells by 1: in
        // half blocks 2 by 2 pixels would show; in octants, all 16.
        let data = pictures::tests::encoded(Format::Png, 4, 4, |x, y| {
            let v = if (x + y) % 2 == 0 { 255 } else { 0 };
            [v, v, v, 255]
        });
        let (_, picture) = pictures::decode(&data, pictures::VIEW).unwrap();
        let mosaic = make(&picture, (10, 4), BLACK, (0, 0, 4, 4), (2, 2), Grid::Octant);
        assert_eq!((mosaic.x, mosaic.y, mosaic.cols, mosaic.rows), (4, 1, 2, 1));
        // A chessboard: blocks 1, 4, 5 and 8, with the last one behind.
        let board = octant(0b0110_0110);
        assert_eq!(mosaic.tile(0, 0), Some((board, BLACK, WHITE)));
        assert_eq!(mosaic.tile(1, 0), Some((board, BLACK, WHITE)));
        // In sextants, three rows of blocks for the four of pixels.
        let mosaic = make(
            &picture,
            (10, 4),
            BLACK,
            (0, 0, 4, 4),
            (2, 2),
            Grid::Sextant,
        );
        assert_eq!((mosaic.cols, mosaic.rows), (2, 1));
        assert!(mosaic.tile(0, 0).is_some());
        // An odd height in half blocks: the last cell has blocks only above.
        let mosaic = make(&picture, (10, 4), BLACK, (0, 0, 4, 4), (2, 3), Grid::Octant);
        assert_eq!(mosaic.rows, 2);
        let (character, ..) = mosaic.tile(0, 1).unwrap();
        assert!((1..16).any(|top| octant(top) == character), "{character:?}");
    }
}
