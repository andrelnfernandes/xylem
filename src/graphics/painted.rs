//! Pictures painted over the cells (Sixel and iTerm2's protocol,
//! docs/plans/terminal-graphics-plan.md): the terminal keeps no image to
//! place or to delete, so Xylem remembers what it painted and where.
//!
//! How a terminal treats painted pixels, and what follows from it:
//!
//! - Writing a character in a cell erases the pixels of that cell. So the
//!   cells of a picture are left alone (`CellDiffOption::Skip`), and a
//!   picture is erased by having its cells written again
//!   (`CellDiffOption::AlwaysUpdate`).
//! - A picture is painted over everything in its rectangle. So one that is
//!   painted goes to the terminal before the cells of the frame do: a menu
//!   drawn over it is then written on top, and cuts its own hole.
//! - A picture sent with every pixel painted covers the one before it in
//!   the same cells, with nothing erased first. One with pixels left out
//!   (the color behind it is not known, so its margin cannot be painted in
//!   it) lets the one before show through them: its cells are erased first,
//!   each written as a space in the color the frame gives it.
//!
//! A frame goes so: while it is drawn, each picture in it is wanted
//! ([`Painted::want`]) and its cells are set to be skipped; whatever is
//! drawn over them after that takes the skip away without knowing. When the
//! frame is whole, [`Painted::settle`] compares what is wanted with what the
//! terminal has, and says what to paint; it changes the cells that must be
//! written again.

use std::sync::Arc;

use ratatui::buffer::{Buffer, CellDiffOption};
use ratatui::style::Color;

use crate::viewer::image::Part;

use super::place::Plan;

/// What a painted picture is: it is painted again only when this changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Key {
    /// The picture of the viewer: which, how it is placed, the part shown.
    Main(u64, Plan, Part),
    /// A small picture of a page of a book: which, and the rows of its
    /// cells that show (the first, and how many).
    Small(u64, u16, u16),
}

/// Cells of the screen: the column and the row of the first, and how many
/// each way.
pub(super) type Rect = (u16, u16, u16, u16);

/// A picture the frame being drawn shows.
struct Wanted {
    key: Key,
    rect: Rect,
    bytes: Arc<[u8]>,
    /// It leaves pixels unpainted: its cells are erased before it.
    clear: bool,
}

/// A picture the terminal shows.
struct Held {
    key: Key,
    rect: Rect,
    bytes: Arc<[u8]>,
    clear: bool,
    /// The cells of its rectangle something else was drawn on, row by row.
    covered: Vec<bool>,
}

/// What to write before the cells of a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Paint {
    pub rect: Rect,
    pub bytes: Arc<[u8]>,
    /// What erases its cells first, when it leaves pixels unpainted; else
    /// nothing.
    pub erase: Vec<u8>,
}

/// What the terminal shows painted, and what the frame being drawn wants.
pub(super) struct Painted {
    wanted: Vec<Wanted>,
    held: Vec<Held>,
    /// The cells of the screen when `held` was painted: on another size the
    /// terminal has nothing (ratatui clears it).
    screen: (u16, u16),
}

impl Painted {
    pub(super) const fn new() -> Self {
        Painted {
            wanted: Vec::new(),
            held: Vec::new(),
            screen: (0, 0),
        }
    }

    /// The sequence made before for `key`, and whether it leaves pixels
    /// unpainted, when the terminal shows it or the frame being drawn already
    /// asked for it: it is not made again.
    pub(super) fn made(&self, key: &Key) -> Option<(Arc<[u8]>, bool)> {
        let wanted = self.wanted.iter().find(|w| w.key == *key);
        wanted.map(|w| (w.bytes.clone(), w.clear)).or_else(|| {
            let held = self.held.iter().find(|h| h.key == *key);
            held.map(|h| (h.bytes.clone(), h.clear))
        })
    }

    /// The frame being drawn shows the picture `key`, the sequence `bytes`,
    /// over the cells `rect`; `clear` says it leaves pixels unpainted.
    pub(super) fn want(&mut self, key: Key, rect: Rect, bytes: Arc<[u8]>, clear: bool) {
        self.wanted.push(Wanted {
            key,
            rect,
            bytes,
            clear,
        });
    }

    /// How many pictures the frame being drawn wants.
    pub(super) fn wanted(&self) -> usize {
        self.wanted.len()
    }

    /// A new frame: nothing wanted yet.
    pub(super) fn begin(&mut self) {
        self.wanted.clear();
    }

    /// The terminal has nothing painted any more (its screen was cleared, or
    /// another program drew on it): everything is painted again.
    pub(super) fn wiped(&mut self) {
        self.held.clear();
    }

    /// Whether the terminal shows a picture.
    #[cfg(test)]
    pub(super) fn holds(&self) -> usize {
        self.held.len()
    }

    /// The frame `buf` is whole. Says what to paint before its cells are
    /// written, and sets to be written again the cells that must be: those
    /// of a picture that left, and those drawn over a picture painted now.
    /// The second value says the terminal changes what it shows painted.
    pub(super) fn settle(&mut self, buf: &mut Buffer) -> (Vec<Paint>, bool) {
        let screen = (buf.area.width, buf.area.height);
        if screen != self.screen {
            self.held.clear();
            self.screen = screen;
        }
        let wanted = std::mem::take(&mut self.wanted);
        let mut paints = Vec::new();
        let mut changed = false;
        // What left, or moved: its cells are written again, which erases
        // its pixels. Not the ones a picture of this frame takes: it covers
        // them itself.
        for held in &self.held {
            if wanted
                .iter()
                .any(|w| w.key == held.key && w.rect == held.rect)
            {
                continue;
            }
            changed = true;
            each_cell(held.rect, |x, y, _| force(buf, x, y));
        }
        let mut now = Vec::with_capacity(wanted.len());
        for w in wanted {
            let mut covered = Vec::with_capacity(usize::from(w.rect.2) * usize::from(w.rect.3));
            each_cell(w.rect, |x, y, _| {
                let skipped = buf
                    .cell((x, y))
                    .is_some_and(|c| c.diff_option == CellDiffOption::Skip);
                covered.push(!skipped);
            });
            let before = self
                .held
                .iter()
                .find(|h| h.key == w.key && h.rect == w.rect);
            // Still there, and nothing uncovered: only what is newly drawn
            // over it is written, and cuts its hole.
            let only_more = before.is_some_and(|h| {
                h.covered.len() == covered.len()
                    && h.covered.iter().zip(&covered).all(|(was, is)| !*was || *is)
            });
            if only_more {
                let was = &before.expect("checked").covered;
                each_cell(w.rect, |x, y, i| {
                    if covered[i] && !was[i] {
                        force(buf, x, y);
                    }
                });
            } else {
                // Painted whole, over what is drawn on it too: that is
                // written again after it.
                changed = true;
                each_cell(w.rect, |x, y, i| {
                    if covered[i] {
                        force(buf, x, y);
                    }
                });
                paints.push(Paint {
                    rect: w.rect,
                    bytes: w.bytes.clone(),
                    erase: if w.clear {
                        erase(buf, w.rect)
                    } else {
                        Vec::new()
                    },
                });
            }
            now.push(Held {
                key: w.key,
                rect: w.rect,
                bytes: w.bytes,
                clear: w.clear,
                covered,
            });
        }
        self.held = now;
        (paints, changed)
    }
}

/// Calls `f` with each cell of `rect`, row by row, and its place in that
/// order.
fn each_cell(rect: Rect, mut f: impl FnMut(u16, u16, usize)) {
    let mut i = 0;
    for row in 0..rect.3 {
        for col in 0..rect.2 {
            f(rect.0.saturating_add(col), rect.1.saturating_add(row), i);
            i += 1;
        }
    }
}

/// The cell is written to the terminal in this frame, whatever it had
/// before. One that is skipped is left so (a picture of this frame takes
/// it), and one with a width of its own keeps it.
fn force(buf: &mut Buffer, x: u16, y: u16) {
    if let Some(cell) = buf.cell_mut((x, y))
        && cell.diff_option == CellDiffOption::None
    {
        cell.set_diff_option(CellDiffOption::AlwaysUpdate);
    }
}

/// The number that sets `color` behind a character (`CSI n m`).
fn behind(color: Color) -> String {
    let plain = |n: u8| n.to_string();
    match color {
        Color::Reset => plain(49),
        Color::Black => plain(40),
        Color::Red => plain(41),
        Color::Green => plain(42),
        Color::Yellow => plain(43),
        Color::Blue => plain(44),
        Color::Magenta => plain(45),
        Color::Cyan => plain(46),
        Color::Gray => plain(47),
        Color::DarkGray => plain(100),
        Color::LightRed => plain(101),
        Color::LightGreen => plain(102),
        Color::LightYellow => plain(103),
        Color::LightBlue => plain(104),
        Color::LightMagenta => plain(105),
        Color::LightCyan => plain(106),
        Color::White => plain(107),
        Color::Indexed(n) => format!("48;5;{n}"),
        Color::Rgb(r, g, b) => format!("48;2;{r};{g};{b}"),
    }
}

/// What erases the cells `rect`: each written as a space in the color the
/// frame `buf` has behind it, which takes the pixels painted on it away.
/// The colors are then as the terminal starts with, which is what ratatui
/// takes them to be when it writes a frame.
fn erase(buf: &Buffer, rect: Rect) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::new();
    for row in 0..rect.3 {
        let y = rect.1.saturating_add(row);
        if y >= buf.area.bottom() {
            break;
        }
        let _ = write!(out, "\x1b[{};{}H", u32::from(y) + 1, u32::from(rect.0) + 1);
        let mut last = None;
        for col in 0..rect.2 {
            let Some(cell) = buf.cell((rect.0.saturating_add(col), y)) else {
                break;
            };
            if last != Some(cell.bg) {
                let _ = write!(out, "\x1b[{}m", behind(cell.bg));
                last = Some(cell.bg);
            }
            out.push(b' ');
        }
    }
    out.extend_from_slice(b"\x1b[0m");
    out
}

/// Writes `paints` to `out`: each at its cells, with the cursor put back
/// where it was (a terminal leaves it where it likes after a picture).
pub(super) fn write(out: &mut impl std::io::Write, paints: &[Paint]) -> std::io::Result<()> {
    for paint in paints {
        out.write_all(&paint.erase)?;
        write!(
            out,
            "\x1b7\x1b[{};{}H",
            u32::from(paint.rect.1) + 1,
            u32::from(paint.rect.0) + 1
        )?;
        out.write_all(&paint.bytes)?;
        out.write_all(b"\x1b8")?;
    }
    Ok(())
}

/// The terminal shows nothing of what follows until [`SYNC_END`]: the
/// picture and the cells of the frame appear together (mode 2026; a terminal
/// without it ignores both).
pub(super) const SYNC_BEGIN: &[u8] = b"\x1b[?2026h";
pub(super) const SYNC_END: &[u8] = b"\x1b[?2026l";

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::layout::Rect as Area;

    /// A terminal, as far as painted pictures go: what each cell shows, a
    /// character or a piece of a picture. A character written in a cell
    /// takes the picture out of it; a picture painted takes every cell of
    /// its rectangle.
    struct Screen {
        width: u16,
        height: u16,
        cells: Vec<Shows>,
        before: Buffer,
        painted: Painted,
        /// Pictures painted and cells written, in all.
        paints: usize,
        writes: usize,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Shows {
        Text(String),
        /// The picture of this sequence, and the cell of it.
        Picture(Vec<u8>, u16, u16),
    }

    /// What a frame draws: the pictures, then what goes over them.
    #[derive(Default, Clone)]
    struct Frame {
        /// The pictures leave pixels unpainted.
        clear: bool,
        pictures: Vec<(u64, Rect)>,
        /// Text drawn after the pictures, over whatever is there.
        over: Vec<(u16, u16, &'static str)>,
    }

    impl Screen {
        fn new(width: u16, height: u16) -> Self {
            Screen {
                width,
                height,
                cells: vec![Shows::Text(" ".into()); usize::from(width) * usize::from(height)],
                before: Buffer::empty(Area::new(0, 0, width, height)),
                painted: Painted::new(),
                paints: 0,
                writes: 0,
            }
        }

        fn at(&self, x: u16, y: u16) -> &Shows {
            &self.cells[usize::from(y) * usize::from(self.width) + usize::from(x)]
        }

        /// Draws `frame` as Xylem does: the screen filled with dots, the
        /// pictures wanted and their cells skipped, the text over them; then
        /// what is painted goes to the terminal, then the cells that differ.
        fn draw(&mut self, frame: &Frame) {
            let mut buf = Buffer::empty(Area::new(0, 0, self.width, self.height));
            for cell in &mut buf.content {
                cell.set_symbol(".");
            }
            self.painted.begin();
            for &(id, rect) in &frame.pictures {
                let bytes: Arc<[u8]> = id.to_le_bytes().to_vec().into();
                self.painted
                    .want(Key::Small(id, 0, rect.3), rect, bytes, frame.clear);
                each_cell(rect, |x, y, _| {
                    if let Some(cell) = buf.cell_mut((x, y)) {
                        cell.set_diff_option(CellDiffOption::Skip);
                    }
                });
            }
            for &(x, y, text) in &frame.over {
                for (i, c) in text.chars().enumerate() {
                    if let Some(cell) = buf.cell_mut((x + i as u16, y)) {
                        // What a widget does: the cell is its own again.
                        *cell = ratatui::buffer::Cell::default();
                        cell.set_symbol(&c.to_string());
                    }
                }
            }
            let (paints, _) = self.painted.settle(&mut buf);
            for paint in &paints {
                self.paints += 1;
                assert_eq!(paint.erase.is_empty(), !frame.clear);
                each_cell(paint.rect, |x, y, _| {
                    if x < self.width && y < self.height {
                        let i = usize::from(y) * usize::from(self.width) + usize::from(x);
                        // One that leaves pixels unpainted shows, through
                        // them, the picture that was there: unless its
                        // cells were erased first.
                        if frame.clear && paint.erase.is_empty() {
                            assert!(
                                !matches!(self.cells[i], Shows::Picture(..)),
                                "the picture before shows through at {x}, {y}"
                            );
                        }
                        self.cells[i] = Shows::Picture(
                            paint.bytes.to_vec(),
                            x - paint.rect.0,
                            y - paint.rect.1,
                        );
                    }
                });
            }
            for (x, y, cell) in self.before.diff(&buf) {
                self.writes += 1;
                let i = usize::from(y) * usize::from(self.width) + usize::from(x);
                self.cells[i] = Shows::Text(cell.symbol().to_string());
            }
            self.before = buf;
        }

        /// The screen shows exactly `frame`: each picture whole but where
        /// text is over it, the text, and dots everywhere else.
        fn check(&self, frame: &Frame) {
            let mut expected =
                vec![Shows::Text(".".into()); usize::from(self.width) * usize::from(self.height)];
            let mut put = |x: u16, y: u16, shows: Shows| {
                if x < self.width && y < self.height {
                    expected[usize::from(y) * usize::from(self.width) + usize::from(x)] = shows;
                }
            };
            for &(id, rect) in &frame.pictures {
                each_cell(rect, |x, y, _| {
                    put(
                        x,
                        y,
                        Shows::Picture(id.to_le_bytes().to_vec(), x - rect.0, y - rect.1),
                    );
                });
            }
            for &(x, y, text) in &frame.over {
                for (i, c) in text.chars().enumerate() {
                    put(x + i as u16, y, Shows::Text(c.to_string()));
                }
            }
            for y in 0..self.height {
                for x in 0..self.width {
                    let i = usize::from(y) * usize::from(self.width) + usize::from(x);
                    assert_eq!(self.at(x, y), &expected[i], "the cell at {x}, {y}");
                }
            }
        }

        fn show(&mut self, frame: &Frame) {
            self.draw(frame);
            self.check(frame);
        }
    }

    fn picture(id: u64, rect: Rect) -> Frame {
        Frame {
            clear: false,
            pictures: vec![(id, rect)],
            over: Vec::new(),
        }
    }

    #[test]
    fn a_picture_shows_and_the_text_around_it_stays() {
        let mut screen = Screen::new(20, 8);
        let frame = picture(1, (3, 1, 10, 5));
        screen.show(&frame);
        assert_eq!(screen.paints, 1);
        // The same frame again: nothing painted, nothing written.
        let writes = screen.writes;
        screen.show(&frame);
        screen.show(&frame);
        assert_eq!((screen.paints, screen.writes), (1, writes));
    }

    #[test]
    fn a_menu_over_a_picture_cuts_its_hole_and_the_picture_comes_back_whole() {
        let mut screen = Screen::new(20, 8);
        let alone = picture(1, (3, 1, 10, 5));
        screen.show(&alone);
        let mut menu = alone.clone();
        menu.over = vec![(5, 2, "menu"), (5, 3, "more")];
        // Opening it paints nothing: its cells are written, and erase the
        // pixels under them.
        screen.show(&menu);
        assert_eq!(screen.paints, 1);
        // The same menu with other words: still nothing painted.
        let mut other = alone.clone();
        other.over = vec![(5, 2, "MENU"), (5, 3, "MORE")];
        screen.show(&other);
        assert_eq!(screen.paints, 1);
        // A longer one: more cells covered, none uncovered.
        let mut longer = alone.clone();
        longer.over = vec![(5, 2, "MENU."), (5, 3, "MORE."), (5, 4, "last")];
        screen.show(&longer);
        assert_eq!(screen.paints, 1);
        // A shorter one uncovers cells: the picture is painted again, and
        // what is still over it written after.
        let mut shorter = alone.clone();
        shorter.over = vec![(5, 2, "ME")];
        screen.show(&shorter);
        assert_eq!(screen.paints, 2);
        // Closed: the picture whole.
        screen.show(&alone);
        assert_eq!(screen.paints, 3);
    }

    #[test]
    fn a_menu_of_blank_cells_hides_the_picture_too() {
        // A cell drawn over the picture that is what the screen had before
        // the picture (a dot, here) would not be written by the difference
        // of the frames alone.
        let mut screen = Screen::new(20, 8);
        let alone = picture(1, (3, 1, 10, 5));
        screen.show(&alone);
        let mut menu = alone.clone();
        menu.over = vec![(4, 2, "....")];
        screen.show(&menu);
        screen.show(&alone);
    }

    #[test]
    fn another_picture_in_the_same_cells_leaves_nothing_of_the_one_before() {
        let mut screen = Screen::new(20, 8);
        screen.show(&picture(1, (3, 1, 10, 5)));
        // The next page.
        screen.show(&picture(2, (3, 1, 10, 5)));
        assert_eq!(screen.paints, 2);
        // A smaller one, inside the place of the other.
        screen.show(&picture(3, (5, 2, 4, 2)));
        // A larger one.
        screen.show(&picture(4, (0, 0, 20, 7)));
        // Moved.
        screen.show(&picture(4, (0, 1, 20, 7)));
        // The same picture, with a menu open while it changes.
        let mut menu = picture(5, (0, 1, 20, 7));
        menu.over = vec![(2, 3, "a menu over the new page")];
        screen.show(&menu);
        screen.show(&picture(5, (0, 1, 20, 7)));
    }

    #[test]
    fn a_picture_with_pixels_left_out_has_its_cells_erased_first() {
        let mut screen = Screen::new(20, 8);
        let page = |id| Frame {
            clear: true,
            ..picture(id, (3, 1, 10, 5))
        };
        // The next page, a smaller one, one with a menu over it: each is
        // painted on erased cells (the terminal of the test fails else).
        screen.show(&page(1));
        screen.show(&page(2));
        let mut small = page(3);
        small.pictures[0].1 = (5, 2, 4, 2);
        screen.show(&small);
        let mut menu = page(4);
        menu.over = vec![(4, 2, "menu")];
        screen.show(&menu);
        screen.show(&page(4));
    }

    #[test]
    fn cells_are_erased_as_spaces_in_the_color_behind_each() {
        let mut buf = Buffer::empty(Area::new(0, 0, 10, 4));
        for x in 0..10 {
            buf[(x, 1)].set_bg(Color::Blue);
            buf[(x, 2)].set_bg(if x < 4 {
                Color::Rgb(1, 2, 3)
            } else {
                Color::Indexed(7)
            });
        }
        let erased = erase(&buf, (2, 1, 4, 2));
        assert_eq!(
            String::from_utf8(erased).unwrap(),
            "\x1b[2;3H\x1b[44m    \x1b[3;3H\x1b[48;2;1;2;3m  \x1b[48;5;7m  \x1b[0m"
        );
        // Past the screen: only what is on it.
        let erased = erase(&buf, (8, 3, 4, 3));
        assert_eq!(
            String::from_utf8(erased).unwrap(),
            "\x1b[4;9H\x1b[49m  \x1b[0m"
        );
        assert_eq!(
            (behind(Color::Gray), behind(Color::White)),
            ("47".into(), "107".into())
        );
    }

    #[test]
    fn a_picture_that_leaves_leaves_no_pixel() {
        let mut screen = Screen::new(20, 8);
        screen.show(&picture(1, (3, 1, 10, 5)));
        screen.show(&Frame::default());
        assert_eq!(screen.painted.holds(), 0);
        // With text where it was.
        screen.show(&picture(1, (3, 1, 10, 5)));
        let text = Frame {
            clear: false,
            pictures: Vec::new(),
            over: vec![(3, 2, "the bytes of the file")],
        };
        screen.show(&text);
    }

    #[test]
    fn several_pictures_each_keep_their_place() {
        let mut screen = Screen::new(30, 10);
        let mut frame = Frame {
            clear: false,
            pictures: vec![(1, (0, 0, 4, 2)), (2, (6, 0, 4, 2)), (3, (0, 4, 8, 3))],
            over: Vec::new(),
        };
        screen.show(&frame);
        assert_eq!(screen.paints, 3);
        // The page scrolls one line: all of them move.
        for p in &mut frame.pictures {
            p.1.1 += 1;
        }
        screen.show(&frame);
        assert_eq!(screen.paints, 6);
        // One leaves, the others are not painted again.
        frame.pictures.remove(1);
        screen.show(&frame);
        assert_eq!(screen.paints, 6);
    }

    #[test]
    fn a_cleared_screen_and_another_size_paint_everything_again() {
        let mut screen = Screen::new(20, 8);
        let frame = picture(1, (3, 1, 10, 5));
        screen.show(&frame);
        // The terminal was cleared (another program ran, Ctrl+L).
        screen.cells.fill(Shows::Text(" ".into()));
        screen.before = Buffer::empty(Area::new(0, 0, 20, 8));
        screen.painted.wiped();
        screen.show(&frame);
        assert_eq!(screen.paints, 2);
        // Another size: ratatui clears the terminal and starts again.
        let mut wider = Screen::new(24, 8);
        wider.painted = std::mem::replace(&mut screen.painted, Painted::new());
        wider.show(&frame);
        assert_eq!(wider.paints, 1);
    }

    #[test]
    fn a_picture_is_written_at_its_cells_with_the_cursor_put_back() {
        let mut paints = [Paint {
            rect: (3, 1, 10, 5),
            bytes: b"PICTURE".to_vec().into(),
            erase: Vec::new(),
        }];
        let mut out = Vec::new();
        write(&mut out, &paints).unwrap();
        assert_eq!(out, b"\x1b7\x1b[2;4HPICTURE\x1b8");
        // What erases its cells goes before it.
        paints[0].erase = b"ERASE".to_vec();
        let mut out = Vec::new();
        write(&mut out, &paints).unwrap();
        assert_eq!(out, b"ERASE\x1b7\x1b[2;4HPICTURE\x1b8");
        assert_eq!(
            (SYNC_BEGIN, SYNC_END),
            (&b"\x1b[?2026h"[..], &b"\x1b[?2026l"[..])
        );
    }

    #[test]
    fn the_sequence_of_a_picture_is_made_once_while_it_shows() {
        let mut painted = Painted::new();
        let key = Key::Small(7, 0, 2);
        assert!(painted.made(&key).is_none());
        painted.begin();
        painted.want(key.clone(), (0, 0, 2, 2), b"seven".to_vec().into(), true);
        // Asked twice in the same frame.
        let made = |painted: &Painted| {
            painted
                .made(&key)
                .map(|(bytes, clear)| (bytes.to_vec(), clear))
        };
        assert_eq!(made(&painted), Some((b"seven".to_vec(), true)));
        let mut buf = Buffer::empty(Area::new(0, 0, 10, 4));
        painted.settle(&mut buf);
        painted.begin();
        assert_eq!(made(&painted), Some((b"seven".to_vec(), true)));
        assert!(painted.made(&Key::Small(8, 0, 2)).is_none());
    }
}
