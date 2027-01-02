//! The graphics of the terminal, for the pictures of the viewer
//! (docs/plans/terminal-graphics-plan.md): whether this terminal draws an
//! image, and by which of three ways.
//!
//! - Kitty's protocol with placeholder cells (`kitty`): the terminal holds
//!   the image, and the cells say where it shows. Only in a terminal known
//!   to understand the placeholder cells, by its `TERM` (or `TERM_PROGRAM`,
//!   see [`known_terminal`]): the query of the protocol does not tell that,
//!   and a terminal with the protocol and without them would show a grid of
//!   strange characters.
//! - iTerm2's protocol (`iterm2`) and Sixel (`sixel`): the pixels are
//!   painted over the cells, and Xylem remembers where (`painted`). In any
//!   terminal that says it has one of them.
//!
//! What a terminal answers is input from outside: read within a time and a
//! size, and only compared with the answer expected (`probe`). Which way is
//! taken, and the terminals left out of one, is in `choose`.
//!
//! The size of a cell in pixels comes from the system when it says it, else
//! from the terminal's answer to `CSI 16 t`: on Windows only that way, since
//! the console does not give the pixels of its window. For Sixel the
//! terminal's answer comes first: Windows Terminal measures a Sixel on cells
//! of 10 by 20 pixels whatever its font, and says so.

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use ratatui::buffer::Buffer;

use crate::config::Pictures;
use crate::viewer::image::{Part, Picture, Shown, View};

mod choose;
mod iterm2;
mod kitty;
mod mosaic;
mod painted;
mod place;
mod probe;
mod sixel;

pub use choose::{Backend, Terminal, describe, known_terminal};
use choose::{choose, compresses, flaws, inside_another};
pub use iterm2::Kind;
pub use kitty::{IMAGE_COLOR, MOST_CELLS, placeholder};
use kitty::{delete, delete_as, transmit, transmit_as};
pub use mosaic::{Grid, mosaic};
use painted::{Key, Painted};
use place::canvas;
pub use place::{Plan, place, whole_size};
use probe::{
    CELL_QUERY, GENERAL_QUERY, ITERM_CELL_QUERY, PLACEHOLDER_QUERY, answered_cell, ask,
    capabilities, placeholders, query, report_cell,
};

/// What the module remembers. One for the whole program; in the tests, one
/// for each thread, so that a test that turns the graphics on does not turn
/// them on for the others.
struct Memory {
    state: State,
    /// The option wants the terminal's graphics.
    wanted: bool,
    /// The pictures go compressed (`o=z`): the terminal is one known to
    /// take them so, by its name and its version.
    compress: bool,
    /// The size of a cell in pixels as the terminal answered it (`CSI 16 t`,
    /// or iTerm2's question), and the columns and rows of the terminal then:
    /// asked again when they change (a font made larger changes both).
    answered_cell: Option<(u16, u16)>,
    cell_for: (u16, u16),
    /// Something to say of this terminal on the information page.
    note: Option<&'static str>,
    /// How long the terminal took to answer: the round trip of the link.
    answer_took: Option<Duration>,
    /// The picture the terminal holds now, and how it is placed (Kitty).
    shown: Option<(u64, Plan, Part)>,
    /// A picture was drawn in the frame being made.
    drawn: bool,
    /// The small pictures the terminal holds besides that one (the images
    /// inside the lines of a book), each in a place of its own; the frame
    /// being made, by its number; and whether one was drawn in it (Kitty).
    small: [Small; SMALL],
    frame: u32,
    small_drawn: bool,
    /// The pictures painted over the cells (Sixel, iTerm2's protocol).
    painted: Painted,
    /// The frame being written began with [`painted::SYNC_BEGIN`].
    sync: bool,
    /// The characters a picture is drawn in where the terminal draws none.
    grid: Grid,
}

/// How many small pictures the terminal holds at most, and how many bytes of
/// pixels in all.
pub const SMALL: usize = 64;
const SMALL_BYTES: u64 = 32 << 20;
/// The number of the image in the first place: the others follow it.
const SMALL_ID: u32 = 0x58_5a_00;

/// A small picture in the terminal: what it is (`0`: the place is free), how
/// many bytes of pixels were sent, and the last frame it was drawn in.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Small {
    key: u64,
    bytes: u32,
    frame: u32,
}

const NO_SMALL: Small = Small {
    key: 0,
    bytes: 0,
    frame: 0,
};

const EMPTY: Memory = Memory {
    state: State::Unknown,
    wanted: false,
    compress: false,
    answered_cell: None,
    cell_for: (0, 0),
    note: None,
    answer_took: None,
    shown: None,
    drawn: false,
    small: [NO_SMALL; SMALL],
    frame: 0,
    small_drawn: false,
    painted: Painted::new(),
    sync: false,
    grid: Grid::Half,
};

#[cfg(not(test))]
static MEMORY: std::sync::Mutex<Memory> = std::sync::Mutex::new(EMPTY);

#[cfg(test)]
thread_local! {
    static MEMORY: std::cell::RefCell<Memory> = const { std::cell::RefCell::new(EMPTY) };
}

/// Reads or changes what is remembered. `None` only in a panic that found
/// it held: nothing is done then.
#[cfg(not(test))]
fn memory<T>(f: impl FnOnce(&mut Memory) -> T) -> Option<T> {
    match MEMORY.try_lock() {
        Ok(mut m) => Some(f(&mut m)),
        Err(std::sync::TryLockError::Poisoned(e)) => Some(f(&mut e.into_inner())),
        Err(std::sync::TryLockError::WouldBlock) => None,
    }
}

#[cfg(test)]
fn memory<T>(f: impl FnOnce(&mut Memory) -> T) -> Option<T> {
    MEMORY.with(|cell| cell.try_borrow_mut().ok().map(|mut m| f(&mut m)))
}

/// What is known of the terminal's graphics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Not asked yet.
    Unknown,
    /// It said nothing of graphics, or it is inside another terminal: never
    /// asked there.
    NotKnown,
    /// Asked, and it did not answer, or not that it has the protocol.
    NoAnswer,
    /// It draws pictures, and did not say the size of a cell in pixels.
    NoCell,
    /// It says it draws pictures, and is known to leave marks when it does.
    Flawed,
    /// It draws pictures: how.
    Yes(Backend),
}

fn store(state: State) {
    memory(|m| m.state = state);
}

pub fn state() -> State {
    memory(|m| m.state).unwrap_or(State::Unknown)
}

/// How the pictures go to the terminal, when they go as pixels.
pub fn backend() -> Option<Backend> {
    match memory(|m| (m.wanted, m.state)) {
        Some((true, State::Yes(backend))) => Some(backend),
        _ => None,
    }
}

/// The characters a picture is drawn in where the terminal draws none, or
/// the option wants none of its graphics: what the option `blocks` says.
pub fn grid() -> Grid {
    memory(|m| m.grid).unwrap_or_default()
}

/// Sets what [`grid`] gives.
pub fn set_grid(grid: Grid) {
    memory(|m| m.grid = grid);
}

/// Something to say of this terminal on the information page.
pub(crate) fn note() -> Option<&'static str> {
    memory(|m| m.note).flatten()
}

/// The pictures go to the terminal compressed (see [`compresses`]).
pub fn compressing() -> bool {
    memory(|m| m.compress).unwrap_or(false)
}

/// The answer took this long or more: the link to the terminal is a slow
/// one (an ssh far away), and a picture goes lighter.
const SLOW: Duration = Duration::from_millis(150);

/// The terminal is far: it took long to answer (see [`SLOW`]).
pub fn slow_link() -> bool {
    memory(|m| m.answer_took.is_some_and(|took| took >= SLOW)).unwrap_or(false)
}

/// Asks the terminal, once, when the option wants its graphics and nothing
/// is known yet. Called between two readings of the keys, with the terminal
/// in raw mode: the answer is read here, before the keys are.
///
/// `auto` takes Kitty's protocol in a terminal known to have its placeholder
/// cells, else what the terminal says it has (see [`choose`]). An option
/// that names a way takes it without that: for a terminal that has it and
/// does not say so (the terminal of VS Code draws Sixel and does not list it
/// in its device attributes). The terminal is asked all the same, for the
/// size of its cells.
pub fn detect(option: Pictures) {
    memory(|m| m.wanted = option != Pictures::Blocks);
    if option == Pictures::Blocks {
        return;
    }
    match state() {
        State::Unknown => {}
        State::Yes(_) => return refresh_cell(),
        _ => return,
    }
    let env = |name: &str| std::env::var(name).ok();
    if inside_another(env) {
        store(State::NotKnown);
        return;
    }
    let kitty = match option {
        Pictures::Auto => known_terminal(env),
        Pictures::Kitty => Some(known_terminal(env).unwrap_or(Terminal::Other)),
        _ => None,
    };
    let started = std::time::Instant::now();
    if let Some(terminal) = kitty {
        let caps = ask(&query()).map(|answer| capabilities(&answer));
        let took = started.elapsed();
        match caps {
            Some(caps) if caps.kitty || (option == Pictures::Kitty && caps.answered) => {
                memory(|m| {
                    m.state = State::Yes(Backend::Kitty(terminal));
                    m.compress = compresses(caps.version.as_deref());
                    m.answered_cell = caps.cell;
                    m.cell_for = terminal_size();
                    m.answer_took = Some(took);
                })
            }
            _ => memory(|m| m.state = State::NoAnswer),
        };
        return;
    }
    let Some(caps) = ask(GENERAL_QUERY).map(|answer| capabilities(&answer)) else {
        store(State::NoAnswer);
        return;
    };
    let took = started.elapsed();
    let chosen = match option {
        Pictures::Iterm2 if caps.answered => forced(
            Backend::Iterm2,
            caps.iterm2
                .map(|cell| choose::iterm_cell(cell, caps.cell))
                .or(caps.cell),
        ),
        Pictures::Sixel if caps.answered => forced(Backend::Sixel, caps.cell),
        Pictures::Iterm2 | Pictures::Sixel => Err(State::NoAnswer),
        _ => choose(&caps).map(|(backend, cell)| (backend, Some(cell))),
    };
    memory(|m| match chosen {
        Ok((backend, cell)) => {
            m.state = State::Yes(backend);
            m.answered_cell = cell;
            m.cell_for = terminal_size();
            m.note = flaws(caps.version.as_deref()).note;
            m.answer_took = Some(took);
        }
        Err(state) => m.state = state,
    });
}

/// For the fuzzing (`fuzz/fuzz_targets/terminal_answer.rs`) and its test:
/// reads `answer` as the answer of a terminal, and checks what the rest of
/// the module takes for granted of what is read.
#[cfg(any(test, fuzzing))]
pub fn read_answer(answer: &[u8]) {
    let caps = capabilities(answer);
    for (w, h) in [caps.cell, caps.iterm2].into_iter().flatten() {
        assert!((1..=1024).contains(&w) && (1..=1024).contains(&h));
    }
    if let Some(version) = &caps.version {
        assert!(version.len() <= 64 && version.bytes().all(|b| (0x20..0x7f).contains(&b)));
    }
    let _ = compresses(caps.version.as_deref());
    // Whatever it says, it is given no way it did not say it has.
    match choose(&caps) {
        Ok((Backend::Sixel, _)) => assert!(caps.sixel && caps.cell.is_some()),
        Ok((Backend::Iterm2, _)) => assert!(caps.iterm2.is_some()),
        Ok((Backend::Kitty(_), _)) => {
            panic!("Kitty's protocol is never chosen from an answer alone")
        }
        Err(_) => {}
    }
    let _ = escaped(answer);
}

/// `bytes` for a report: printable ASCII as it is, an escape as `ESC`, the
/// rest by its number. Nothing of it can act on the terminal it is printed
/// on.
fn escaped(bytes: &[u8]) -> String {
    let mut text = String::new();
    for &b in bytes {
        match b {
            0x1b => text.push_str("ESC "),
            0x20..=0x7e => text.push(b as char),
            _ => text.push_str(&format!("\\x{b:02x}")),
        }
    }
    text
}

/// `xy --graphics`: what this terminal is asked, what it answers byte for
/// byte, what is read from that, and how pictures are drawn in it with the
/// option `option`. For whoever reports a terminal the author does not have.
/// Called with the terminal in raw mode.
pub fn report(option: Pictures) -> String {
    let env = |name: &str| std::env::var(name).ok();
    let mut lines = Vec::new();
    for name in ["TERM", "TERM_PROGRAM", "COLORTERM"] {
        let value = env(name).unwrap_or_default();
        lines.push(format!("{name}={}", escaped(value.as_bytes())));
    }
    if inside_another(env) {
        lines.push(
            "inside another terminal (Xylem's own, tmux, screen or Zellij): not asked".into(),
        );
    } else {
        let asked = match known_terminal(env) {
            Some(_) => query(),
            None => GENERAL_QUERY.to_string(),
        };
        lines.push(format!("asked: {}", escaped(asked.as_bytes())));
        let started = std::time::Instant::now();
        match ask(&asked) {
            None => lines.push("answered: nothing (not a terminal)".into()),
            Some(answer) => {
                let took = started.elapsed().as_millis();
                lines.push(format!(
                    "answered ({} bytes, {took} ms): {}",
                    answer.len(),
                    escaped(&answer)
                ));
                let caps = capabilities(&answer);
                let size = |cell: Option<(u16, u16)>| match cell {
                    Some((w, h)) => format!("{w} x {h} pixels"),
                    None => "not said".into(),
                };
                lines.push(format!(
                    "device attributes: {}",
                    if caps.answered { "yes" } else { "no" }
                ));
                lines.push(format!(
                    "name and version: {}",
                    caps.version.as_deref().unwrap_or("not said")
                ));
                lines.push(format!(
                    "Kitty's protocol: {}",
                    if caps.kitty { "yes" } else { "no" }
                ));
                lines.push(format!("Sixel: {}", if caps.sixel { "yes" } else { "no" }));
                lines.push(format!(
                    "iTerm2's protocol, its cell: {}",
                    size(caps.iterm2)
                ));
                lines.push(format!("cell (CSI 16 t): {}", size(caps.cell)));
                // Where Kitty's protocol answered: whether its placeholder
                // cells can be asked for (Kitty 0.50.0 and later).
                if caps.kitty
                    && let Some(answer) = ask(PLACEHOLDER_QUERY)
                {
                    lines.push(format!("asked: {}", escaped(PLACEHOLDER_QUERY.as_bytes())));
                    lines.push(format!("answered: {}", escaped(&answer)));
                    lines.push(format!(
                        "placeholder cells, by the feature query: {}",
                        match placeholders(&answer) {
                            Some(true) => "yes",
                            Some(false) => "not said",
                            None => "not answered",
                        }
                    ));
                }
            }
        }
    }
    lines.push(format!(
        "cell (the system): {}",
        match system_cell() {
            Some((w, h)) => format!("{w} x {h} pixels"),
            None => "not said".into(),
        }
    ));
    detect(option);
    if let Some((w, h)) = memory(|m| m.answered_cell).flatten() {
        lines.push(format!("cell (the one used): {w} x {h} pixels"));
    }
    lines.push(format!(
        "pictures = \"{}\": {}",
        crate::config::Choice::as_str(option),
        describe(option)
    ));
    if slow_link() {
        lines.push("slow link: pictures go lighter".into());
    }
    // In raw mode a line feed does not go back to the first column.
    lines.join("\r\n") + "\r\n"
}

/// The way the option names, with the cell the terminal answered, else the
/// one the system says.
fn forced(
    backend: Backend,
    cell: Option<(u16, u16)>,
) -> Result<(Backend, Option<(u16, u16)>), State> {
    if cell.is_some() || system_cell().is_some() {
        Ok((backend, cell))
    } else {
        Err(State::NoCell)
    }
}

/// Asks the size of a cell again when it comes from the terminal's answer
/// and the terminal has other columns or rows since: the font may have
/// changed. Nothing when the terminal never answered it, or (for Kitty's
/// protocol) the system says the size.
fn refresh_cell() {
    let Some((Some(_), before, State::Yes(backend))) =
        memory(|m| (m.answered_cell, m.cell_for, m.state))
    else {
        return;
    };
    let now = terminal_size();
    if now == before || (!backend.painted() && system_cell().is_some()) {
        return;
    }
    let cell = match backend {
        Backend::Iterm2 => ask(ITERM_CELL_QUERY).and_then(|answer| {
            report_cell(&answer).map(|cell| choose::iterm_cell(cell, answered_cell(&answer)))
        }),
        _ => ask(CELL_QUERY).as_deref().and_then(answered_cell),
    };
    memory(|m| {
        m.cell_for = now;
        if cell.is_some() {
            m.answered_cell = cell;
        }
    });
}

/// The columns and rows of the terminal; `(0, 0)` when not known.
fn terminal_size() -> (u16, u16) {
    #[cfg(not(test))]
    return ratatui::crossterm::terminal::size().unwrap_or((0, 0));
    #[cfg(test)]
    TEST_SCREEN.get()
}

/// Pictures go to the terminal as graphics: the option wants it, and the
/// terminal answered that it draws them.
pub fn on() -> bool {
    backend().is_some()
}

/// How a video player shows a video with the whole terminal (Alt+P): by
/// Kitty's protocol, by Sixel (in a picture of the pixels of the screen but
/// its last row, which a Sixel would scroll, a whole number of bands), or in
/// half blocks when the terminal draws no pictures or only by iTerm2's
/// protocol, which no player writes.
pub fn video() -> crate::players::Whole {
    use crate::players::Whole;
    match backend() {
        Some(Backend::Kitty(_)) => Whole::Kitty,
        Some(Backend::Sixel) => match (cell_size(), terminal_size()) {
            (Some(cell), screen) if screen.0 > 0 && screen.1 > 1 => video_pixels(cell, screen)
                .map_or(Whole::Blocks, |(width, height)| Whole::Sixel {
                    width,
                    height,
                }),
            _ => Whole::Blocks,
        },
        _ => Whole::Blocks,
    }
}

/// The pixels of a Sixel video on a screen of `screen` cells of `cell`
/// pixels: all its columns, its rows but the last, and a height that is a
/// whole number of bands of six.
fn video_pixels(cell: (u16, u16), screen: (u16, u16)) -> Option<(u32, u32)> {
    let width = u32::from(screen.0) * u32::from(cell.0);
    let height = u32::from(screen.1.saturating_sub(1)) * u32::from(cell.1) / 6 * 6;
    (width > 0 && height > 0).then_some((width, height))
}

/// The size of a cell in pixels, when pictures go to the terminal as
/// graphics and the system says it: what a page that reserves cells for
/// its images needs.
pub fn cell() -> Option<(u16, u16)> {
    if !on() {
        return None;
    }
    #[cfg(not(test))]
    return cell_size();
    #[cfg(test)]
    TEST_CELL.get()
}

/// The color behind a picture, for the pixels of it that are transparent and
/// the margin around it in the cells it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Behind {
    pub color: [u8; 3],
    /// The terminal shows exactly this color there (the theme gives it in
    /// RGB). Else it is only near: the theme names one of the terminal's
    /// own colors, whose tone Xylem cannot know.
    pub exact: bool,
}

/// How the cells of a picture are filled, for the terminal to show it there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    /// Each cell gets its placeholder ([`placeholder`]), in this color: the
    /// terminal draws in it the part of the image it names.
    Placeholders([u8; 3]),
    /// The cells are left as the terminal has them
    /// (`CellDiffOption::Skip`): the pixels are painted over them.
    Skip,
}

/// Shows a small picture with the terminal's graphics, besides the one of
/// the viewer: `rgba` is its pixels, `size` by `size`, to fill `cells`
/// whole, and `key` (never 0) tells it from the others. Of its rows of
/// cells, `rows.1` show, from `rows.0`, the first of them at the cell `at`
/// of the screen; `bg` is the color behind it.
///
/// With Kitty's protocol it is sent the first time, into a place of its own;
/// while it is drawn in each frame the terminal keeps it. Painted, the rows
/// that show are painted when they change. Gives how to fill its cells;
/// `None` when the graphics are off, or there is no room for one more.
pub fn show_small(
    key: u64,
    rgba: &[u8],
    size: (u32, u32),
    cells: (u16, u16),
    at: (u16, u16),
    rows: (u16, u16),
    bg: Behind,
) -> Option<Fill> {
    let backend = backend()?;
    if backend.painted() {
        return paint_small(backend, key, rgba, size, cells, at, rows, bg);
    }
    #[cfg(not(test))]
    let color = show_small_to(&mut std::io::stdout(), key, rgba, size, cells);
    #[cfg(test)]
    let color = show_small_to(&mut std::io::sink(), key, rgba, size, cells);
    color.map(Fill::Placeholders)
}

/// The rows `rows` of a small picture, painted (see [`show_small`]).
#[allow(clippy::too_many_arguments)]
fn paint_small(
    backend: Backend,
    key: u64,
    rgba: &[u8],
    size: (u32, u32),
    cells: (u16, u16),
    at: (u16, u16),
    (first, shown): (u16, u16),
    bg: Behind,
) -> Option<Fill> {
    let right = rgba.len() as u64 == u64::from(size.0) * u64::from(size.1) * 4;
    if key == 0 || !right || rgba.is_empty() || cells.0 == 0 || cells.1 == 0 || shown == 0 {
        return None;
    }
    if rgba.len() as u64 > SMALL_BYTES || u32::from(first) + u32::from(shown) > u32::from(cells.1) {
        return None;
    }
    // A picture painted on the last row of the screen scrolls it.
    let screen = terminal_size();
    if screen.1 > 0 && u32::from(at.1) + u32::from(shown) >= u32::from(screen.1) {
        return None;
    }
    let key = Key::Small(key, first, shown);
    let made = memory(|m| (m.painted.wanted() < SMALL).then(|| m.painted.made(&key)))??;
    let (bytes, clear) = match made {
        Some(made) => made,
        None => {
            // The rows of pixels of the rows of cells that show.
            let row = |cell_row: u16| {
                (u64::from(cell_row) * u64::from(size.1) / u64::from(cells.1)) as usize
            };
            let (from, to) = (row(first), row(first + shown));
            let width = size.0 as usize;
            let part = &rgba[from * width * 4..to * width * 4];
            let size = (width, to - from);
            let (made, clear) = encode(backend, part, size, (cells.0, shown), bg, Kind::Page)?;
            (Arc::from(made), clear)
        }
    };
    memory(|m| {
        m.painted
            .want(key, (at.0, at.1, cells.0, shown), bytes, clear);
        m.small_drawn = true;
    });
    Some(Fill::Skip)
}

/// `rgba`, `size` pixels of four bytes, at half the size each way: each
/// pixel the mean of four (an odd last column or row is left out).
fn halved(rgba: &[u8], (width, height): (usize, usize)) -> (Vec<u8>, (usize, usize)) {
    let (w, h) = (width / 2, height / 2);
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let at = |dx: usize, dy: usize| {
                    u32::from(rgba[((y * 2 + dy) * width + x * 2 + dx) * 4 + c])
                };
                out.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
            }
        }
    }
    (out, (w, h))
}

/// A pixel less opaque than this is left unpainted, where the color behind
/// the picture is not known exactly.
const UNPAINTED_UNDER: u8 = 128;

/// `rgba`, `size` pixels of four bytes, as the sequence that paints it over
/// `cells` with `backend`, and whether it leaves pixels unpainted.
///
/// With the color behind it known exactly, the picture is laid over that
/// color: every pixel is painted, and the picture covers what was in its
/// cells. Else what is transparent in it is left unpainted, for the
/// terminal's own color to show there (the margin around a picture would
/// come out in another tone).
fn encode(
    backend: Backend,
    rgba: &[u8],
    size: (usize, usize),
    cells: (u16, u16),
    bg: Behind,
    kind: Kind,
) -> Option<(Vec<u8>, bool)> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for p in rgba.as_chunks::<4>().0 {
        let a = u32::from(p[3]);
        rgb.extend([0, 1, 2].map(|c| {
            ((u32::from(p[c]) * a + u32::from(bg.color[c]) * (255 - a) + 127) / 255) as u8
        }));
    }
    let clear = !bg.exact && rgba.as_chunks::<4>().0.iter().any(|p| p[3] < 255);
    // Far away, a photograph goes without the dots that break its repeats
    // (a third fewer bytes), as a page does.
    let kind = if slow_link() && backend == Backend::Sixel {
        Kind::Page
    } else {
        kind
    };
    match backend {
        Backend::Sixel => {
            let painted: Option<Vec<bool>> = clear.then(|| {
                let pixels = rgba.as_chunks::<4>().0.iter();
                pixels.map(|p| p[3] >= UNPAINTED_UNDER).collect()
            });
            let made = sixel::encode(
                &rgb,
                size.0,
                size.1,
                kind == Kind::Photo,
                painted.as_deref(),
            )?;
            Some((made, clear))
        }
        Backend::Iterm2 => {
            let made = iterm2::encode(&rgb, clear.then_some(rgba), size, cells, kind, slow_link())?;
            // A JPEG has no transparent pixel: nothing shows through it.
            let jpeg = made.windows(5).any(|w| w == b":/9j/");
            Some((made, clear && !jpeg))
        }
        Backend::Kitty(_) => None,
    }
}

fn show_small_to(
    out: &mut impl Write,
    key: u64,
    rgba: &[u8],
    size: (u32, u32),
    cells: (u16, u16),
) -> Option<[u8; 3]> {
    let most = MOST_CELLS as u16;
    let right = rgba.len() as u64 == u64::from(size.0) * u64::from(size.1) * 4;
    if key == 0 || !right || rgba.is_empty() || cells.0 == 0 || cells.1 == 0 {
        return None;
    }
    if cells.0 > most || cells.1 > most || rgba.len() as u64 > SMALL_BYTES {
        return None;
    }
    let (mut small, frame) = memory(|m| (m.small, m.frame))?;
    let color = |place: usize| {
        let id = SMALL_ID + place as u32;
        [(id >> 16) as u8, (id >> 8) as u8, id as u8]
    };
    let place = match small.iter().position(|s| s.key == key) {
        Some(place) => place,
        None => {
            // Room for it: the ones not drawn for the longest go first.
            let held =
                |small: &[Small; SMALL]| small.iter().map(|s| u64::from(s.bytes)).sum::<u64>();
            while held(&small) + rgba.len() as u64 > SMALL_BYTES {
                let oldest = (0..SMALL)
                    .filter(|&i| small[i].key != 0 && small[i].frame != frame)
                    .min_by_key(|&i| small[i].frame)?;
                delete_as(out, SMALL_ID + oldest as u32).ok()?;
                small[oldest] = NO_SMALL;
            }
            let place = match small.iter().position(|s| s.key == 0) {
                Some(free) => free,
                None => {
                    let oldest = (0..SMALL)
                        .filter(|&i| small[i].frame != frame)
                        .min_by_key(|&i| small[i].frame)?;
                    delete_as(out, SMALL_ID + oldest as u32).ok()?;
                    oldest
                }
            };
            transmit_as(out, SMALL_ID + place as u32, rgba, size, cells).ok()?;
            small[place] = Small {
                key,
                bytes: rgba.len() as u32,
                frame,
            };
            place
        }
    };
    small[place].frame = frame;
    memory(|m| {
        m.small = small;
        m.small_drawn = true;
    });
    Some(color(place))
}

/// The size of a cell in pixels: for Kitty's protocol as the system says
/// it, else as the terminal answered it; for a picture painted, the
/// terminal's answer first (it is the grid the terminal measures the picture
/// on). `None` when neither says, and the proportions of a picture cannot be
/// kept then.
#[cfg_attr(test, allow(dead_code))]
fn cell_size() -> Option<(u16, u16)> {
    let answered = memory(|m| m.answered_cell).flatten();
    if backend().is_some_and(Backend::painted) {
        answered.or_else(system_cell)
    } else {
        system_cell().or(answered)
    }
}

/// The size of a cell in pixels as the system says it (the pixels and the
/// cells of the window): never on Windows, where crossterm does not have
/// them.
fn system_cell() -> Option<(u16, u16)> {
    #[cfg(test)]
    return None;
    #[cfg(not(test))]
    {
        let w = ratatui::crossterm::terminal::window_size().ok()?;
        if w.columns == 0 || w.rows == 0 {
            return None;
        }
        let cell = (w.width / w.columns, w.height / w.rows);
        (cell.0 > 0 && cell.1 > 0).then_some(cell)
    }
}

/// Shows `picture` with the terminal's graphics in a frame of `area` cells
/// whose first cell is `at` on the screen, whole or the part `view` asks
/// for, over the color `bg`; `kind` says whether it is a page or a
/// photograph. With Kitty's protocol it is sent when the
/// terminal does not hold it placed so already; painted, it is written with
/// the frame when what shows of it changes. Gives the cells it takes, what
/// of the picture shows and how to fill those cells. `None` when the picture
/// goes in half blocks: the graphics are off, or the size of a cell is not
/// known.
pub fn show(
    picture: &Picture,
    at: (u16, u16),
    area: (u16, u16),
    view: View,
    bg: Behind,
    kind: Kind,
) -> Option<(Plan, Shown, Fill)> {
    let backend = backend()?;
    #[cfg(not(test))]
    let cell = cell_size()?;
    // A test has no terminal: the cells are of the size it says, and what
    // would be sent goes nowhere.
    #[cfg(test)]
    let cell = TEST_CELL.get()?;
    if backend.painted() {
        return paint(backend, picture, at, area, cell, view, bg, kind);
    }
    #[cfg(not(test))]
    let shown = show_with(&mut std::io::stdout(), picture, area, cell, view);
    #[cfg(test)]
    let shown = show_with(&mut std::io::sink(), picture, area, cell, view);
    shown.map(|(plan, shown)| (plan, shown, Fill::Placeholders(IMAGE_COLOR)))
}

#[cfg(test)]
thread_local! {
    static TEST_CELL: std::cell::Cell<Option<(u16, u16)>> = const { std::cell::Cell::new(None) };
    static TEST_SCREEN: std::cell::Cell<(u16, u16)> = const { std::cell::Cell::new((0, 0)) };
}

/// For a test: the pictures sent compressed in this thread, or not.
#[cfg(test)]
pub(crate) fn compress_for_test(on: bool) {
    memory(|m| m.compress = on);
}

/// For a test of the screen: the graphics on in this thread, with cells of
/// `cell` pixels.
#[cfg(test)]
pub(crate) fn on_for_test(cell: (u16, u16)) {
    backend_for_test(Backend::Kitty(Terminal::Ghostty), cell);
}

/// As [`on_for_test`], with the pictures going by `backend`.
#[cfg(test)]
pub(crate) fn backend_for_test(backend: Backend, cell: (u16, u16)) {
    memory(|m| {
        m.state = State::Yes(backend);
        m.wanted = true;
    });
    TEST_CELL.set(Some(cell));
}

/// `picture` painted (see [`show`]).
#[allow(clippy::too_many_arguments)]
fn paint(
    backend: Backend,
    picture: &Picture,
    at: (u16, u16),
    mut area: (u16, u16),
    cell: (u16, u16),
    view: View,
    bg: Behind,
    kind: Kind,
) -> Option<(Plan, Shown, Fill)> {
    // A picture painted on the last row of the screen scrolls it: the frame
    // ends one row above.
    let screen = terminal_size();
    if screen.1 > 0 && u32::from(at.1) + u32::from(area.1) >= u32::from(screen.1) {
        area.1 = (screen.1 - 1).saturating_sub(at.1);
    }
    let (plan, shown) = place(picture.original(), picture.size(), area, cell, view)?;
    let key = Key::Main(picture.serial(), plan, shown.part);
    let (bytes, clear) = match memory(|m| m.painted.made(&key))? {
        Some(made) => made,
        None => {
            let mut rgba = canvas(picture, &plan, shown.part);
            let mut size = (plan.canvas.0 as usize, plan.canvas.1 as usize);
            // Far away, a picture the terminal fits to its cells goes with
            // half the pixels each way: a quarter of the bytes.
            if backend == Backend::Iterm2 && slow_link() && size.0 >= 2 && size.1 >= 2 {
                (rgba, size) = halved(&rgba, size);
            }
            let (made, clear) = encode(backend, &rgba, size, (plan.cols, plan.rows), bg, kind)?;
            (Arc::from(made), clear)
        }
    };
    let rect = (at.0 + plan.x, at.1 + plan.y, plan.cols, plan.rows);
    memory(|m| {
        m.painted.want(key, rect, bytes, clear);
        m.drawn = true;
    });
    Some((plan, shown, Fill::Skip))
}

fn show_with(
    out: &mut impl Write,
    picture: &Picture,
    area: (u16, u16),
    cell: (u16, u16),
    view: View,
) -> Option<(Plan, Shown)> {
    let (plan, shown) = place(picture.original(), picture.size(), area, cell, view)?;
    let wanted = (picture.serial(), plan, shown.part);
    if memory(|m| m.shown) != Some(Some(wanted)) {
        // The image held, and its placement, go first: a terminal that kept
        // the placement of a picture sent before, of another size, could
        // place the new one in it, shifted and cut (seen in Ghostty).
        if memory(|m| m.shown.is_some()) == Some(true) {
            delete(out).ok()?;
        }
        let rgba = canvas(picture, &plan, shown.part);
        transmit(out, &rgba, plan.canvas, (plan.cols, plan.rows)).ok()?;
    }
    memory(|m| {
        m.shown = Some(wanted);
        m.drawn = true;
    });
    Some((plan, shown))
}

/// Before a frame is drawn: no picture in it yet.
pub fn begin_frame() {
    memory(|m| {
        m.drawn = false;
        m.small_drawn = false;
        // Never 0: the frame of a place that was never drawn.
        m.frame = m.frame.wrapping_add(1).max(1);
        m.painted.begin();
    });
}

/// The frame is drawn in `buf`, and not written yet: the pictures painted
/// go to the terminal now, before its cells, so that what is drawn over a
/// picture is written over it. The cells of a picture that left are set to
/// be written again, which erases it.
pub fn finish(buf: &mut Buffer) {
    finish_to(&mut std::io::stdout(), buf);
}

fn finish_to(out: &mut impl Write, buf: &mut Buffer) {
    let Some((paints, changed)) = memory(|m| m.painted.settle(buf)) else {
        return;
    };
    if !changed {
        return;
    }
    // The picture and the cells appear together.
    let sent = out
        .write_all(painted::SYNC_BEGIN)
        .and_then(|()| painted::write(out, &paints));
    if sent.is_ok() {
        memory(|m| m.sync = true);
    }
}

/// After a frame is written: if no picture was in it, the terminal lets go
/// of the one it holds (the viewer closed, went to another file or to the
/// bytes).
pub fn end_frame() {
    end_frame_to(&mut std::io::stdout());
}

fn end_frame_to(out: &mut impl Write) {
    if memory(|m| !m.drawn && m.shown.is_some()) == Some(true) {
        forget_shown(out);
    }
    // A frame with no small picture: the page that had them is gone.
    if memory(|m| !m.small_drawn) == Some(true) {
        forget_small(out);
    }
    if memory(|m| std::mem::take(&mut m.sync)) == Some(true) {
        let _ = out.write_all(painted::SYNC_END);
        let _ = out.flush();
    }
}

/// On the way out, and in a panic: the terminal lets go of the picture.
pub fn forget() {
    forget_to(&mut std::io::stdout());
}

/// The screen of the terminal was cleared, or another program drew on it:
/// what was painted is gone, and is painted again in the next frame.
pub fn wiped() {
    memory(|m| m.painted.wiped());
}

fn forget_to(out: &mut impl Write) {
    forget_shown(out);
    forget_small(out);
    wiped();
}

fn forget_shown(out: &mut impl Write) {
    if memory(|m| m.shown.take().is_some()) == Some(true) {
        let _ = delete(out);
    }
}

fn forget_small(out: &mut impl Write) {
    let Some(small) = memory(|m| std::mem::replace(&mut m.small, [NO_SMALL; SMALL])) else {
        return;
    };
    for (place, s) in small.iter().enumerate() {
        if s.key != 0 {
            let _ = delete_as(out, SMALL_ID + place as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::kitty::DIACRITICS;
    use super::place::plan;
    use super::probe::{WAIT, ended, says_ok, version};
    use super::*;
    use std::time::Duration;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn only_kitty_and_ghostty_are_known_and_never_inside_another_terminal() {
        assert_eq!(
            known_terminal(env(&[("TERM", "xterm-kitty")])),
            Some(Terminal::Kitty)
        );
        assert_eq!(
            known_terminal(env(&[("TERM", "xterm-ghostty")])),
            Some(Terminal::Ghostty)
        );
        for term in [
            "xterm-256color",
            "screen-256color",
            "tmux-256color",
            "",
            "xterm-kitty2",
        ] {
            assert_eq!(known_terminal(env(&[("TERM", term)])), None, "{term}");
        }
        assert_eq!(known_terminal(env(&[])), None);
        // tmux and the terminal inside Xylem keep the TERM of the one outside.
        assert_eq!(
            known_terminal(env(&[
                ("TERM", "xterm-ghostty"),
                ("TMUX", "/tmp/tmux-1000/default,1,0")
            ])),
            None
        );
        assert_eq!(
            known_terminal(env(&[("TERM", "xterm-kitty"), ("XY_TERMINAL", "1")])),
            None
        );
    }

    #[test]
    fn ghostty_without_its_terminfo_is_known_by_term_program() {
        // noctty on Windows, portable: no entry for xterm-ghostty.
        assert_eq!(
            known_terminal(env(&[
                ("TERM", "xterm-256color"),
                ("TERM_PROGRAM", "ghostty")
            ])),
            Some(Terminal::Ghostty)
        );
        // screen keeps the TERM_PROGRAM of the terminal outside it.
        assert_eq!(
            known_terminal(env(&[
                ("TERM", "screen-256color"),
                ("TERM_PROGRAM", "ghostty")
            ])),
            None
        );
        assert_eq!(
            known_terminal(env(&[
                ("TERM", "xterm-256color"),
                ("TERM_PROGRAM", "ghostty"),
                ("TMUX", "/tmp/tmux-1000/default,1,0")
            ])),
            None
        );
        for program in ["WezTerm", "vscode", "Ghostty", ""] {
            assert_eq!(
                known_terminal(env(&[
                    ("TERM", "xterm-256color"),
                    ("TERM_PROGRAM", program)
                ])),
                None,
                "{program}"
            );
        }
        assert_eq!(known_terminal(env(&[("TERM_PROGRAM", "ghostty")])), None);
    }

    #[test]
    fn the_query_is_one_pixel_the_cell_and_then_the_device_attributes() {
        assert_eq!(
            query(),
            "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[>0q\x1b[16t\x1b[c"
        );
        assert_eq!(CELL_QUERY, "\x1b[16t\x1b[c");
    }

    #[test]
    fn the_cell_is_read_from_its_answer_and_nothing_else() {
        assert_eq!(answered_cell(b"\x1b[6;20;10t"), Some((10, 20)));
        // Inside the whole answer, as noctty gives it.
        let whole = b"\x1b_Gi=31;OK\x1b\\\x1bP>|noctty 1.4.102\x1b\\\x1b[6;17;8t\x1b[?62;22;52c";
        assert_eq!(answered_cell(whole), Some((8, 17)));
        assert!(says_ok(whole) && ended(whole));
        for hostile in [
            &b""[..],
            b"\x1b[6;20;10",
            b"\x1b[6;0;10t",
            b"\x1b[6;20;0t",
            b"\x1b[6;20;1025t",
            b"\x1b[6;99999999999;10t",
            b"\x1b[6;-20;10t",
            b"\x1b[6;20t",
            b"\x1b[6;;10t",
            b"\x1b[6;20;10;5t",
            b"\x1b[4;600;800t",
            b"\x1b[6;2 0;10t",
        ] {
            assert_eq!(answered_cell(hostile), None, "{hostile:?}");
        }
        assert_eq!(answered_cell(b"\x1b[6;1024;1t"), Some((1, 1024)));
    }

    #[test]
    fn the_version_is_read_from_its_answer_only() {
        // What the author's Ghostty answered on 2026-12-08, byte for byte,
        // between the answer of the graphics and the device attributes.
        let ghostty = b"\x1b_Gi=31;OK\x1b\\\x1bP>|ghostty 1.3.0-dev+0000000\x1b\\\x1b[?62;22;52c";
        assert_eq!(version(ghostty), Some("ghostty 1.3.0-dev+0000000"));
        assert!(says_ok(ghostty) && ended(ghostty));
        assert_eq!(
            version(b"\x1bP>|kitty(0.35.2)\x1b\\\x1b[?62;c"),
            Some("kitty(0.35.2)")
        );
        let long = [&b"\x1bP>|"[..], &[b'1'; 65], b"\x1b\\"].concat();
        for hostile in [
            &b""[..],
            b"\x1b[?62;4c",
            b"\x1bP>|ghostty 1.4.0",
            b"\x1bP>|ghostty\x071.4.0\x1b\\",
            b"\x1bP>|ghostty \xc3\xa91.4.0\x1b\\",
            b"P>|ghostty 1.4.0\x1b\\",
            &long,
        ] {
            assert_eq!(version(hostile), None, "{hostile:?}");
        }
    }

    #[test]
    fn the_name_in_the_answer_decides_never_the_term() {
        // Ghostty 1.3 with TERM=xterm-kitty left from an old setup: known as
        // Kitty by its TERM, but its answer says what it is.
        assert!(!compresses(Some("ghostty 1.3.0-dev+0000000")));
        // A Kitty that does not say its version: not compressed.
        assert!(!compresses(None));
        assert!(!compresses(Some("kitty")));
        assert!(!compresses(Some("WezTerm 20240203")));
    }

    #[test]
    fn the_wait_covers_a_slow_ssh() {
        // An answer later than the wait is read as keys; over ssh the
        // round trip can pass 200 ms.
        assert!(WAIT >= Duration::from_secs(1));
    }

    #[test]
    fn only_kitty_and_ghostty_from_1_4_0_are_sent_compressed() {
        assert!(compresses(Some("kitty(0.35.2)")));
        let ghostty = |v: &str| compresses(Some(v));
        for old in [
            "ghostty 1.3.0-dev+0000000",
            "ghostty 1.3.2",
            "ghostty 1.4.0-dev",
            "ghostty 1.4.0-dev+abc",
            "ghostty 1.4",
            "ghostty 1.4.0.1",
            "ghostty abc",
            "ghostty 1.4.x",
            "ghostty ",
            "1.4.0",
        ] {
            assert!(!ghostty(old), "{old}");
        }
        for new in [
            "ghostty 1.4.0",
            "ghostty 1.4.0+abc",
            "ghostty 1.4.1-dev",
            "ghostty 1.10.0",
            "ghostty 2.0.0",
        ] {
            assert!(ghostty(new), "{new}");
        }
    }

    #[test]
    fn a_compressed_picture_is_one_zlib_stream_of_its_pixels() {
        use std::io::Read;
        let picture = picture(300, 200);
        compress_for_test(true);
        let mut sent = Vec::new();
        show_with(&mut sent, &picture, (200, 100), (10, 20), View::default()).unwrap();
        compress_for_test(false);
        let seqs = sequences(&sent);
        assert!(seqs[0].0.contains(",o=z,"), "{}", seqs[0].0);
        assert!(seqs[1..].iter().all(|(keys, _)| !keys.contains("o=")));
        let zipped: Vec<u8> = seqs
            .iter()
            .flat_map(|(_, data)| data_encoding::BASE64.decode(data.as_bytes()).unwrap())
            .collect();
        let mut unzipped = Vec::new();
        flate2::read::ZlibDecoder::new(zipped.as_slice())
            .read_to_end(&mut unzipped)
            .unwrap();
        assert_eq!(unzipped, picture.scaled(300, 200));
        assert!(zipped.len() < unzipped.len());
    }

    #[test]
    fn only_the_exact_answer_says_the_terminal_has_graphics() {
        assert!(says_ok(b"\x1b_Gi=31;OK\x1b\\\x1b[?62;4c"));
        // What Ghostty 1.x answered on 2026-12-06, byte for byte.
        let ghostty = b"\x1b_Gi=31;OK\x1b\\\x1b[?62;22;52c";
        assert!(says_ok(ghostty) && ended(ghostty));
        // Keys typed meanwhile, around it.
        assert!(says_ok(b"jj\x1b_Gi=31;OK\x1b\\k\x1b[?1;2c"));
        for hostile in [
            &b""[..],
            b"\x1b[?62;4c",
            b"\x1b_Gi=31;ENOTSUPPORTED:no\x1b\\\x1b[?62c",
            b"\x1b_Gi=32;OK\x1b\\",
            b"\x1b_Gi=31;OK",
            b"_Gi=31;OK\x1b\\",
            b"\x1b_Gi=31,p=1;OK\x1b\\",
            b"OK OK OK",
            &[0xff; 300],
        ] {
            assert!(!says_ok(hostile), "{hostile:?}");
        }
    }

    #[test]
    fn the_wait_ends_with_the_answer_to_the_device_attributes() {
        assert!(ended(b"\x1b[?62;4c"));
        assert!(ended(b"\x1b_Gi=31;OK\x1b\\\x1b[?1;2c"));
        assert!(ended(b"\x1b[?c"));
        for not_yet in [
            &b""[..],
            b"\x1b[?62;4",
            b"\x1b[?",
            b"\x1b[62c",
            b"\x1b[?62x4c",
            b"\x1b_Gi=31;OK\x1b\\",
        ] {
            assert!(!ended(not_yet), "{not_yet:?}");
        }
    }

    #[test]
    fn the_information_page_says_how_pictures_are_drawn() {
        assert!(!on());
        assert_eq!(
            describe(Pictures::Auto),
            "half blocks (no graphics known in this terminal)"
        );
        store(State::NoAnswer);
        detect(Pictures::Auto);
        assert!(!on());
        assert_eq!(
            describe(Pictures::Auto),
            "half blocks (the terminal did not answer for its graphics)"
        );
        store(State::Yes(Backend::Kitty(Terminal::Ghostty)));
        assert_eq!(state(), State::Yes(Backend::Kitty(Terminal::Ghostty)));
        assert!(on());
        assert_eq!(
            describe(Pictures::Auto),
            "the terminal's graphics (Ghostty)"
        );
        compress_for_test(true);
        assert_eq!(
            describe(Pictures::Auto),
            "the terminal's graphics (Ghostty, compressed)"
        );
        compress_for_test(false);
        assert_eq!(
            describe(Pictures::Blocks),
            "half blocks (the option says so)"
        );
        // The option turned off: no graphics, and nothing asked again.
        detect(Pictures::Blocks);
        assert!(!on());
        assert_eq!(state(), State::Yes(Backend::Kitty(Terminal::Ghostty)));
        detect(Pictures::Auto);
        assert!(on());
        store(State::Unknown);
        detect(Pictures::Blocks);
        assert_eq!(state(), State::Unknown);
    }

    use crate::viewer::image::{self as pictures, Format};

    const NOWHERE: Behind = Behind {
        color: [0; 3],
        exact: false,
    };

    pub(super) fn picture(w: u32, h: u32) -> Picture {
        let data = pictures::tests::encoded(Format::Png, w, h, |x, y| {
            [x as u8, y as u8, 7, if (x, y) == (0, 0) { 0 } else { 255 }]
        });
        let limits = pictures::Limits {
            keep: pictures::KEEP_GRAPHICS,
            ..pictures::VIEW
        };
        pictures::decode(&data, limits).unwrap().1
    }

    /// The sequences in `sent`: the keys of each and its data.
    fn sequences(sent: &[u8]) -> Vec<(String, String)> {
        let text = std::str::from_utf8(sent).unwrap();
        text.split("\x1b_G")
            .skip(1)
            .map(|part| {
                let part = part.strip_suffix("\x1b\\").expect("each one ends");
                let (keys, data) = part.split_once(';').unwrap_or((part, ""));
                (keys.to_string(), data.to_string())
            })
            .collect()
    }

    /// The pixels a transmission carries.
    fn pixels(sent: &[u8]) -> Vec<u8> {
        sequences(sent)
            .iter()
            .flat_map(|(_, data)| data_encoding::BASE64.decode(data.as_bytes()).unwrap())
            .collect()
    }

    #[test]
    fn a_placeholder_cell_says_its_row_and_its_column() {
        assert_eq!(placeholder(0, 0), "\u{10EEEE}\u{305}\u{305}");
        assert_eq!(placeholder(2, 1), "\u{10EEEE}\u{30D}\u{30E}");
        assert_eq!(placeholder(296, 0), "\u{10EEEE}\u{305}\u{1D244}");
        // The table of the protocol: 297 marks, in order, none twice.
        assert!(DIACRITICS.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(IMAGE_COLOR, [0x58, 0x59, 0x4c]);
    }

    #[test]
    fn a_picture_is_placed_whole_in_the_middle_and_never_made_larger() {
        // Cells of 10 by 20 pixels, a frame of 100 by 30 cells: 1000 by 600.
        let at = |size| plan(size, (100, 30), (10, 20)).unwrap();
        // Small: its own size, in the cells it touches.
        let p = at((95, 50));
        assert_eq!((p.width, p.height, p.cols, p.rows), (95, 50, 10, 3));
        assert_eq!((p.x, p.y, p.canvas), (45, 13, (100, 60)));
        // Wide: the whole width, the height by the proportion.
        let p = at((4000, 1000));
        assert_eq!((p.width, p.height, p.cols, p.rows), (1000, 250, 100, 13));
        assert_eq!((p.x, p.y, p.canvas), (0, 8, (1000, 260)));
        // Tall: the whole height.
        let p = at((600, 1200));
        assert_eq!((p.width, p.height, p.cols, p.rows), (300, 600, 30, 30));
        assert_eq!((p.x, p.y), (35, 0));
        // Exactly the room.
        let p = at((1000, 600));
        assert_eq!((p.cols, p.rows, p.x, p.y), (100, 30, 0, 0));
        // No more cells than the protocol can number.
        let p = plan((9000, 10), (400, 5), (10, 20)).unwrap();
        assert_eq!((p.cols, p.width, p.x), (297, 2970, 51));
        for (size, area, cell) in [
            ((0, 5), (10, 10), (8, 16)),
            ((5, 5), (0, 10), (8, 16)),
            ((5, 5), (10, 0), (8, 16)),
            ((5, 5), (10, 10), (0, 16)),
        ] {
            assert_eq!(plan(size, area, cell), None);
        }
    }

    #[test]
    fn the_image_goes_in_the_sequence_itself_in_pieces_and_never_compressed() {
        // 5 by 3 pixels in cells of 4 by 4: two cells by one, a canvas of 8
        // by 4 with the picture in the middle, transparent around it.
        let picture = picture(5, 3);
        let mut sent = Vec::new();
        let (plan, _) = show_with(&mut sent, &picture, (10, 5), (4, 4), View::default()).unwrap();
        assert_eq!((plan.cols, plan.rows, plan.canvas), (2, 1, (8, 4)));
        let seqs = sequences(&sent);
        assert_eq!(seqs.len(), 1);
        assert_eq!(
            seqs[0].0,
            "q=2,i=5790028,p=1,a=T,U=1,f=32,t=d,s=8,v=4,c=2,r=1,m=0"
        );
        let got = pixels(&sent);
        assert_eq!(got.len(), 8 * 4 * 4);
        let at = |x: usize, y: usize| &got[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4];
        // One pixel of margin on the left, none above (4 - 3 = 1, halved).
        assert_eq!(at(0, 0), [0, 0, 0, 0]);
        assert_eq!(at(2, 0), [1, 0, 7, 255]);
        assert_eq!(at(5, 2), [4, 2, 7, 255]);
        assert_eq!(at(6, 0), [0, 0, 0, 0]);
        assert_eq!(at(3, 3), [0, 0, 0, 0]);

        // A larger one: several pieces of 4096 characters, all but the last
        // saying that more comes, and only the first with the keys.
        let picture = self::picture(300, 200);
        let mut sent = Vec::new();
        show_with(&mut sent, &picture, (200, 100), (10, 20), View::default()).unwrap();
        let mut seqs = sequences(&sent);
        // The picture sent before goes first, with its placement.
        assert_eq!(seqs.remove(0).0, "q=2,a=d,d=I,i=5790028");
        let start = sent.windows(2).position(|w| w == b"\x1b\\").unwrap() + 2;
        let sent = sent[start..].to_vec();
        assert!(seqs.len() > 2, "{}", seqs.len());
        assert!(
            seqs[0]
                .0
                .starts_with("q=2,i=5790028,p=1,a=T,U=1,f=32,t=d,s=300,v=200,")
        );
        assert!(seqs[0].0.ends_with(",m=1"));
        for (keys, data) in &seqs[1..seqs.len() - 1] {
            assert_eq!((keys.as_str(), data.len()), ("q=2,m=1", 4096));
        }
        assert_eq!(seqs.last().unwrap().0, "q=2,m=0");
        assert_eq!(pixels(&sent), picture.scaled(300, 200));
        // Never compressed: a zlib stream made here brought Ghostty down.
        assert!(seqs.iter().all(|(keys, _)| !keys.contains("o=")));
        // Nothing in what is sent but the keys and base64.
        let allowed = |b: &u8| b.is_ascii_alphanumeric() || b"+/=,;_\\\x1b".contains(b);
        assert!(sent.iter().all(allowed));
    }

    #[test]
    fn a_picture_is_sent_once_and_again_only_when_its_place_changes() {
        let one = picture(40, 20);
        let mut sent = Vec::new();
        let (first, _) = show_with(&mut sent, &one, (20, 10), (8, 16), View::default()).unwrap();
        assert!(!sent.is_empty());
        // The same frame drawn again: nothing sent.
        let mut again = Vec::new();
        assert_eq!(
            show_with(&mut again, &one, (20, 10), (8, 16), View::default()).map(|s| s.0),
            Some(first)
        );
        assert!(again.is_empty());
        // A frame too small for it: sent again, smaller.
        show_with(&mut again, &one, (3, 10), (8, 16), View::default()).unwrap();
        // The one held is let go first, with its placement.
        assert_eq!(sequences(&again)[0].0, "q=2,a=d,d=I,i=5790028");
        assert!(sequences(&again)[1].0.contains("p=1,a=T"));
        assert!(sequences(&again)[1].0.contains("s=24,v=16,c=3,r=1"));
        // Another picture in the same place: sent.
        let two = picture(40, 20);
        let mut other = Vec::new();
        show_with(&mut other, &two, (3, 10), (8, 16), View::default()).unwrap();
        assert!(!other.is_empty());
    }

    #[test]
    fn an_enlarged_picture_sends_only_the_part_that_shows() {
        // 40 by 20 pixels in a frame of two cells by one, 10 by 20 each: at
        // one pixel for one, 20 by 20 of it show, from the middle.
        let one = picture(40, 20);
        let actual = View {
            scale: Some(1.0),
            center: (0.5, 0.5),
            ..View::default()
        };
        let mut sent = Vec::new();
        let (plan, shown) = show_with(&mut sent, &one, (2, 1), (10, 20), actual).unwrap();
        assert_eq!(shown.part, (10, 0, 20, 20));
        assert_eq!((plan.cols, plan.rows, plan.canvas), (2, 1, (20, 20)));
        assert_eq!(pixels(&sent), one.sample((10, 0, 20, 20), (20, 20)));
        // The same view again: nothing sent. Moved: sent again.
        let mut again = Vec::new();
        show_with(&mut again, &one, (2, 1), (10, 20), actual).unwrap();
        assert!(again.is_empty());
        let right = View {
            scale: Some(1.0),
            center: (1.0, 0.5),
            ..View::default()
        };
        let (_, shown) = show_with(&mut again, &one, (2, 1), (10, 20), right).unwrap();
        assert_eq!(shown.part, (20, 0, 20, 20));
        assert!(!again.is_empty());
        // Whole, it is never made larger: its own 40 by 20, in four cells.
        let mut whole = Vec::new();
        let (plan, shown) =
            show_with(&mut whole, &one, (20, 10), (10, 20), View::default()).unwrap();
        assert_eq!((shown.scale, shown.out), (1.0, (40, 20)));
        assert_eq!((plan.cols, plan.rows), (4, 1));
        // Enlarged four times, it fills the frame it is given.
        let large = View {
            scale: Some(4.0),
            center: (0.5, 0.5),
            ..View::default()
        };
        let (plan, shown) = show_with(&mut whole, &one, (20, 10), (10, 20), large).unwrap();
        assert_eq!((shown.part, shown.out), ((0, 0, 40, 20), (160, 80)));
        assert_eq!((plan.cols, plan.rows), (16, 4));
    }

    #[test]
    fn a_frame_with_no_picture_takes_it_out_of_the_terminal() {
        let one = picture(8, 8);
        begin_frame();
        show_with(&mut Vec::new(), &one, (20, 10), (8, 16), View::default()).unwrap();
        // Drawn in this frame: it stays.
        assert_eq!(memory(|m| !m.drawn && m.shown.is_some()), Some(false));
        // The next frame has none: deleted, by its number, once.
        begin_frame();
        assert_eq!(memory(|m| !m.drawn && m.shown.is_some()), Some(true));
        let mut out = Vec::new();
        forget_to(&mut out);
        assert_eq!(out, b"\x1b_Gq=2,a=d,d=I,i=5790028\x1b\\");
        let mut out = Vec::new();
        forget_to(&mut out);
        assert!(out.is_empty());
        // Shown again after that: sent again.
        let mut sent = Vec::new();
        show_with(&mut sent, &one, (20, 10), (8, 16), View::default()).unwrap();
        assert!(!sent.is_empty());
    }

    #[test]
    fn small_pictures_each_take_a_place_and_are_sent_once() {
        let rgba = vec![9u8; 2 * 3 * 4];
        let show = |out: &mut Vec<u8>, key| show_small_to(out, key, &rgba, (2, 3), (1, 1));
        begin_frame();
        let mut sent = Vec::new();
        let first = show(&mut sent, 7).unwrap();
        // Its number, in the color of its cells: not the one of the viewer.
        assert_eq!(first, [0x58, 0x5a, 0x00]);
        assert_ne!(first, IMAGE_COLOR);
        let seqs = sequences(&sent);
        assert_eq!(seqs.len(), 1);
        assert_eq!(
            seqs[0].0,
            "q=2,i=5790208,p=1,a=T,U=1,f=32,t=d,s=2,v=3,c=1,r=1,m=0"
        );
        // The same one again, in this frame and in the next: nothing sent.
        let mut again = Vec::new();
        assert_eq!(show(&mut again, 7), Some(first));
        begin_frame();
        assert_eq!(show(&mut again, 7), Some(first));
        assert!(again.is_empty());
        // Another one: another place.
        let second = show(&mut again, 8).unwrap();
        assert_eq!(second, [0x58, 0x5a, 0x01]);
        assert!(sequences(&again)[0].0.starts_with("q=2,i=5790209,p=1,a=T"));
        // What cannot be a picture is not sent.
        let mut none = Vec::new();
        assert_eq!(show_small_to(&mut none, 0, &rgba, (2, 3), (1, 1)), None);
        assert_eq!(show_small_to(&mut none, 9, &rgba, (2, 2), (1, 1)), None);
        assert_eq!(show_small_to(&mut none, 9, &rgba, (2, 3), (0, 1)), None);
        assert_eq!(show_small_to(&mut none, 9, &rgba, (2, 3), (298, 1)), None);
        assert_eq!(show_small_to(&mut none, 9, &[], (0, 0), (1, 1)), None);
        assert!(none.is_empty());
    }

    #[test]
    fn past_the_places_the_small_picture_not_drawn_for_longest_goes() {
        let rgba = vec![1u8; 4];
        let show = |out: &mut Vec<u8>, key| show_small_to(out, key, &rgba, (1, 1), (1, 1));
        // A frame with one more than there are places: the last has none.
        begin_frame();
        let mut out = Vec::new();
        for key in 1..=SMALL as u64 {
            assert!(show(&mut out, key).is_some(), "{key}");
        }
        assert_eq!(sequences(&out).len(), SMALL);
        let mut over = Vec::new();
        assert_eq!(show(&mut over, 1000), None);
        assert!(over.is_empty());
        // In the next frame all but the first are drawn again; a new one
        // then takes the place of the first, which is deleted.
        begin_frame();
        for key in 2..=SMALL as u64 {
            show(&mut over, key).unwrap();
        }
        assert!(over.is_empty());
        let color = show(&mut over, 1000).unwrap();
        assert_eq!(color, [0x58, 0x5a, 0x00]);
        let seqs = sequences(&over);
        assert_eq!(seqs[0].0, "q=2,a=d,d=I,i=5790208");
        assert!(seqs[1].0.starts_with("q=2,i=5790208,p=1,a=T"));
        // The first is no longer held: asked for again, it is sent again,
        // but every place was drawn in this frame.
        assert_eq!(show(&mut Vec::new(), 1), None);
    }

    #[test]
    fn a_frame_with_no_small_picture_takes_them_all_out() {
        let rgba = vec![1u8; 4];
        begin_frame();
        show_small_to(&mut Vec::new(), 5, &rgba, (1, 1), (1, 1)).unwrap();
        show_small_to(&mut Vec::new(), 6, &rgba, (1, 1), (1, 1)).unwrap();
        // Drawn in this frame: they stay.
        let mut out = Vec::new();
        end_frame_to(&mut out);
        assert!(out.is_empty());
        // The next frame has none: both deleted, each by its number.
        begin_frame();
        end_frame_to(&mut out);
        let seqs = sequences(&out);
        let keys: Vec<&str> = seqs.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(keys, ["q=2,a=d,d=I,i=5790208", "q=2,a=d,d=I,i=5790209"]);
        let mut out = Vec::new();
        end_frame_to(&mut out);
        forget_to(&mut out);
        assert!(out.is_empty());
        // On the way out too.
        begin_frame();
        show_small_to(&mut Vec::new(), 5, &rgba, (1, 1), (1, 1)).unwrap();
        forget_to(&mut out);
        assert_eq!(sequences(&out).len(), 1);
        // With the graphics off, nothing.
        assert_eq!(
            show_small(5, &rgba, (1, 1), (1, 1), (0, 0), (0, 1), NOWHERE),
            None
        );
        assert_eq!(cell(), None);
    }

    #[test]
    fn with_the_graphics_off_nothing_is_shown_through_them() {
        assert!(!on());
        assert_eq!(
            show(
                &picture(8, 8),
                (0, 0),
                (20, 10),
                View::default(),
                NOWHERE,
                Kind::Photo
            ),
            None
        );
    }
}

/// Whatever the zoom, the point, the part kept and the frame, a picture is
/// placed and drawn without a panic: one closed Xylem while zooming
/// (2026-12-11), from a `clamp` whose ends rounding had crossed.
#[cfg(test)]
mod no_panic {
    use super::*;
    use crate::viewer::image;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn any_view_of_any_picture_is_drawn(
            size in (1u32..60, 1u32..90),
            area in (1u16..40, 1u16..30),
            cell in (1u16..12, 1u16..24),
            scale in prop::option::of(0.01f64..20.0),
            center in (-0.5f64..1.5, -0.5f64..1.5),
            width in any::<bool>(),
            bounds in prop::option::of((0.0f64..1.0, 0.0f64..1.0, 0.0f64..1.0, 0.0f64..1.0)),
        ) {
            let picture = tests::picture(size.0, size.1);
            let view = View { scale, center, width, bounds };
            let _ = show_with(&mut std::io::sink(), &picture, area, cell, view);
            // In half blocks, and picking a part of what shows.
            let frame = (u32::from(area.0), u32::from(area.1) * 2);
            let fit = image::blocks_fit(picture.original(), frame);
            if let Some(shown) = image::layout(picture.original(), picture.size(), frame, fit, view) {
                let _ = picture.fit_part(area.0, area.1, [0, 0, 0], shown.part, shown.out);
                let at = (center.0 * 100.0, center.1 * 100.0);
                let a = image::picture_point(&shown, frame, at);
                let _ = image::framing(a, (center.1, center.0), picture.original(), frame, fit);
            }
        }
    }
}

/// A picture shown by Sixel and by iTerm2's protocol, from `show` to what is
/// written to the terminal.
#[cfg(test)]
mod painted_tests {
    use super::*;
    use ratatui::buffer::CellDiffOption;
    use ratatui::layout::Rect;

    const BG: Behind = Behind {
        color: [10, 20, 30],
        exact: true,
    };

    /// Draws a frame: `show` for `picture` in `area`, its cells filled as it
    /// says, then what is written before the cells and after them.
    fn frame(
        picture: Option<&Picture>,
        area: Rect,
        buf: &mut Buffer,
    ) -> (Option<(Plan, Fill)>, Vec<u8>) {
        begin_frame();
        let shown = picture.and_then(|p| {
            show(
                p,
                (area.x, area.y),
                (area.width, area.height),
                View::default(),
                BG,
                Kind::Page,
            )
        });
        if let Some((plan, _, fill)) = shown {
            assert_eq!(fill, Fill::Skip);
            for row in 0..plan.rows {
                for col in 0..plan.cols {
                    let at = (area.x + plan.x + col, area.y + plan.y + row);
                    buf.cell_mut(at)
                        .unwrap()
                        .set_diff_option(CellDiffOption::Skip);
                }
            }
        }
        let mut out = Vec::new();
        finish_to(&mut out, buf);
        end_frame_to(&mut out);
        (shown.map(|(plan, _, fill)| (plan, fill)), out)
    }

    fn screen() -> Buffer {
        Buffer::empty(Rect::new(0, 0, 40, 12))
    }

    #[test]
    fn a_sixel_picture_is_painted_once_at_its_cells_inside_one_update() {
        backend_for_test(Backend::Sixel, (10, 20));
        // 40 by 40 pixels in cells of 10 by 20: four cells by two, in the
        // middle of a frame of 20 by 6 at (5, 2).
        let picture = tests::picture(40, 40);
        let area = Rect::new(5, 2, 20, 6);
        let (shown, out) = frame(Some(&picture), area, &mut screen());
        let (plan, _) = shown.unwrap();
        assert_eq!((plan.x, plan.y, plan.cols, plan.rows), (8, 2, 4, 2));
        let text = String::from_utf8_lossy(&out);
        // The update begins, the cursor is kept, moved to row 5 and column
        // 14 (from 1), the picture, the cursor back, the update ends.
        assert!(
            text.starts_with("\x1b[?2026h\x1b7\x1b[5;14H\x1bP0;1;0q\"1;1;40;40"),
            "{text:?}"
        );
        assert!(text.ends_with("\x1b\\\x1b8\x1b[?2026l"), "{text:?}");
        let start = out.windows(2).position(|w| w == b"\x1bP").unwrap();
        let end = out.windows(2).rposition(|w| w == b"\x1b\\").unwrap() + 2;
        let (w, h, pixels) = sixel::tests::decode(&out[start..end]);
        assert_eq!((w, h), (40, 40));
        assert!(pixels.iter().all(Option::is_some));
        // The same frame again: nothing written at all.
        let (_, again) = frame(Some(&picture), area, &mut screen());
        assert!(again.is_empty(), "{again:?}");
        // The picture gone: nothing painted, its cells written again.
        let mut buf = screen();
        let (_, gone) = frame(None, area, &mut buf);
        assert_eq!(gone, b"\x1b[?2026h\x1b[?2026l");
        let forced = |x: u16, y: u16| buf[(x, y)].diff_option == CellDiffOption::AlwaysUpdate;
        assert!(forced(13, 4) && forced(16, 5));
        assert!(!forced(12, 4) && !forced(17, 5) && !forced(13, 3) && !forced(13, 6));
    }

    #[test]
    fn an_iterm2_picture_is_a_file_over_its_cells() {
        backend_for_test(Backend::Iterm2, (10, 20));
        let picture = tests::picture(40, 40);
        let (shown, out) = frame(Some(&picture), Rect::new(0, 0, 20, 6), &mut screen());
        let (plan, _) = shown.unwrap();
        let start = out.windows(2).position(|w| w == b"\x1b]").unwrap();
        let end = out.iter().position(|b| *b == 0x07).unwrap() + 1;
        assert_eq!(&out[..start], b"\x1b[?2026h\x1b7\x1b[3;9H");
        assert_eq!(&out[end..], b"\x1b8\x1b[?2026l");
        let (file, cells) = iterm2::tests::parts(&out[start..end]);
        assert_eq!(cells, (plan.cols, plan.rows));
        // A page: a PNG of the canvas, every pixel opaque, the transparent
        // one of the picture in the color behind it.
        let back = ::image::load_from_memory(&file).unwrap().into_rgb8();
        assert_eq!((back.width(), back.height()), (40, 40));
        assert_eq!(back.get_pixel(0, 0).0, BG.color);
        assert_eq!(back.get_pixel(3, 2).0, [3, 2, 7]);
    }

    #[test]
    fn with_the_color_behind_not_known_the_margin_is_left_unpainted_and_erased_first() {
        backend_for_test(Backend::Sixel, (10, 20));
        // 35 by 30 pixels in cells of 10 by 20: a canvas of 40 by 40, with
        // a margin around the picture.
        let picture = tests::picture(35, 30);
        let area = Rect::new(0, 0, 20, 6);
        let mut buf = screen();
        for cell in &mut buf.content {
            cell.set_bg(ratatui::style::Color::Blue);
        }
        begin_frame();
        let near = Behind {
            color: [0, 0, 200],
            exact: false,
        };
        let (plan, _, _) =
            show(&picture, (0, 0), (20, 6), View::default(), near, Kind::Page).unwrap();
        for row in 0..plan.rows {
            for col in 0..plan.cols {
                let at = (area.x + plan.x + col, area.y + plan.y + row);
                buf.cell_mut(at)
                    .unwrap()
                    .set_diff_option(CellDiffOption::Skip);
            }
        }
        let mut out = Vec::new();
        finish_to(&mut out, &mut buf);
        end_frame_to(&mut out);
        let text = String::from_utf8_lossy(&out);
        // Its four cells by two are erased in the blue of the frame, then
        // it is painted.
        assert!(
            text.starts_with(
                "\x1b[?2026h\x1b[3;9H\x1b[44m    \x1b[4;9H\x1b[44m    \x1b[0m\x1b7\x1b[3;9H\x1bP"
            ),
            "{text:?}"
        );
        let start = out.windows(2).position(|w| w == b"\x1bP").unwrap();
        let end = out.windows(2).rposition(|w| w == b"\x1b\\").unwrap() + 2;
        let (w, h, pixels) = sixel::tests::decode(&out[start..end]);
        assert_eq!((w, h), (40, 40));
        // The margin, and the transparent pixel of the picture, unpainted.
        let at = |x: usize, y: usize| pixels[y * 40 + x];
        assert!(at(0, 0).is_none() && at(39, 39).is_none() && at(20, 2).is_none());
        assert!(
            at(2, 5).is_none(),
            "the transparent first pixel of the picture"
        );
        assert!(at(20, 20).is_some() && at(3, 5).is_some());
        // With the color known exactly, every pixel is painted and nothing
        // is erased.
        forget_to(&mut Vec::new());
        let (_, out) = frame(Some(&picture), area, &mut screen());
        assert!(out.starts_with(b"\x1b[?2026h\x1b7"), "no erasing");
        let start = out.windows(2).position(|w| w == b"\x1bP").unwrap();
        let end = out.windows(2).rposition(|w| w == b"\x1b\\").unwrap() + 2;
        assert!(
            sixel::tests::decode(&out[start..end])
                .2
                .iter()
                .all(Option::is_some)
        );
    }

    #[test]
    fn a_picture_is_kept_off_the_last_row_of_the_screen() {
        backend_for_test(Backend::Sixel, (10, 20));
        TEST_SCREEN.set((40, 12));
        // A tall picture in a frame that ends on the last row: one row less.
        let picture = tests::picture(40, 400);
        let (shown, _) = frame(Some(&picture), Rect::new(0, 2, 40, 10), &mut screen());
        let (plan, _) = shown.unwrap();
        assert_eq!(plan.rows, 9);
        // A frame that ends above it: all its rows.
        forget_to(&mut Vec::new());
        let (shown, _) = frame(Some(&picture), Rect::new(0, 0, 40, 10), &mut screen());
        assert_eq!(shown.unwrap().0.rows, 10);
        TEST_SCREEN.set((0, 0));
    }

    #[test]
    fn another_page_is_made_and_painted_and_the_same_one_is_not_made_again() {
        backend_for_test(Backend::Sixel, (10, 20));
        let (one, two) = (tests::picture(40, 40), tests::picture(40, 40));
        let area = Rect::new(0, 0, 20, 6);
        let (_, first) = frame(Some(&one), area, &mut screen());
        let (_, second) = frame(Some(&two), area, &mut screen());
        assert!(!first.is_empty() && !second.is_empty());
        // A menu over it and away again: painted again, the same bytes.
        let mut buf = screen();
        begin_frame();
        let (plan, _, _) = show(&two, (0, 0), (20, 6), View::default(), BG, Kind::Page).unwrap();
        for row in 0..plan.rows {
            for col in 0..plan.cols {
                let at = (plan.x + col, plan.y + row);
                buf.cell_mut(at)
                    .unwrap()
                    .set_diff_option(CellDiffOption::Skip);
            }
        }
        // The menu: one cell of the picture.
        buf.cell_mut((plan.x, plan.y))
            .unwrap()
            .set_diff_option(CellDiffOption::None);
        let mut out = Vec::new();
        finish_to(&mut out, &mut buf);
        end_frame_to(&mut out);
        assert!(out.is_empty(), "opening a menu paints nothing");
        assert_eq!(
            buf[(plan.x, plan.y)].diff_option,
            CellDiffOption::AlwaysUpdate
        );
        let (_, back) = frame(Some(&two), area, &mut screen());
        assert_eq!(back, second);
    }

    #[test]
    fn the_rows_that_show_of_a_small_picture_are_painted() {
        backend_for_test(Backend::Sixel, (4, 8));
        // Two cells by three, 8 by 24 pixels: each row of cells its own gray.
        let rgba: Vec<u8> = (0..24u8)
            .flat_map(|y| [[y / 8 * 100, y / 8 * 100, y / 8 * 100, 255]; 8])
            .flatten()
            .collect();
        begin_frame();
        let fill = show_small(9, &rgba, (8, 24), (2, 3), (6, 4), (1, 2), BG);
        assert_eq!(fill, Some(Fill::Skip));
        let mut buf = screen();
        let mut out = Vec::new();
        finish_to(&mut out, &mut buf);
        end_frame_to(&mut out);
        let text = String::from_utf8_lossy(&out);
        // The second and the third rows of cells: 8 by 16 pixels, at (6, 4).
        assert!(
            text.contains("\x1b7\x1b[5;7H\x1bP0;1;0q\"1;1;8;16"),
            "{text:?}"
        );
        // What cannot be shown is not.
        begin_frame();
        for (key, rows) in [(0u64, (0u16, 1u16)), (9, (0, 0)), (9, (2, 2)), (9, (3, 1))] {
            assert_eq!(
                show_small(key, &rgba, (8, 24), (2, 3), (0, 0), rows, BG),
                None
            );
        }
        assert_eq!(
            show_small(9, &rgba[4..], (8, 24), (2, 3), (0, 0), (0, 1), BG),
            None
        );
        // On the last row of the screen it would scroll it.
        TEST_SCREEN.set((40, 12));
        assert_eq!(
            show_small(9, &rgba, (8, 24), (2, 3), (0, 10), (0, 2), BG),
            None
        );
        assert!(show_small(9, &rgba, (8, 24), (2, 3), (0, 9), (0, 2), BG).is_some());
        TEST_SCREEN.set((0, 0));
    }

    #[test]
    fn a_report_shows_what_came_and_cannot_act_on_the_terminal() {
        assert_eq!(
            escaped(b"\x1b[?61;4c\x07\x1b]52;c;x\x1b\\\xff"),
            "ESC [?61;4cESC ]52;c;xESC \\\\xff".replace("cESC", "c\\x07ESC")
        );
        assert!(
            escaped(&(0u8..=255).collect::<Vec<_>>())
                .bytes()
                .all(|b| (0x20..=0x7e).contains(&b))
        );
    }

    #[test]
    fn a_video_by_sixel_is_told_the_pixels_of_the_screen_but_its_last_row() {
        use crate::players::Whole;
        // Windows Terminal: 120 by 30 cells of 10 by 20.
        assert_eq!(video_pixels((10, 20), (120, 30)), Some((1200, 576)));
        assert_eq!(video_pixels((8, 17), (80, 24)), Some((640, 390)));
        assert_eq!(video_pixels((10, 20), (120, 1)), None);
        assert_eq!(video_pixels((10, 20), (0, 30)), None);
        assert_eq!(video(), Whole::Blocks);
        backend_for_test(Backend::Kitty(Terminal::Kitty), (10, 20));
        assert_eq!(video(), Whole::Kitty);
        // iTerm2's protocol: no player writes it.
        backend_for_test(Backend::Iterm2, (10, 20));
        assert_eq!(video(), Whole::Blocks);
    }

    #[test]
    fn far_away_an_iterm2_picture_goes_with_half_the_pixels_and_as_a_jpeg() {
        let rgba = [
            [0u8, 0, 0, 255],
            [100, 0, 0, 255],
            [9, 9, 9, 255],
            [100, 0, 0, 255],
            [200, 0, 0, 255],
            [9, 9, 9, 255],
        ]
        .concat();
        assert_eq!(halved(&rgba, (3, 2)), (vec![100, 0, 0, 255], (1, 1)));
        backend_for_test(Backend::Iterm2, (10, 20));
        assert!(!slow_link());
        memory(|m| m.answer_took = Some(SLOW));
        assert!(slow_link());
        let picture = tests::picture(40, 40);
        let (_, out) = frame(Some(&picture), Rect::new(0, 0, 20, 6), &mut screen());
        let start = out.windows(2).position(|w| w == b"\x1b]").unwrap();
        let end = out.iter().position(|b| *b == 0x07).unwrap() + 1;
        let (file, cells) = iterm2::tests::parts(&out[start..end]);
        // The same cells, a JPEG of 20 by 20.
        assert_eq!(cells, (4, 2));
        assert!(file.starts_with(&[0xff, 0xd8, 0xff]));
        let back = ::image::load_from_memory(&file).unwrap();
        assert_eq!((back.width(), back.height()), (20, 20));
        memory(|m| m.answer_took = Some(SLOW - Duration::from_millis(1)));
        assert!(!slow_link());
    }

    #[test]
    fn the_information_page_names_the_way_and_why_not() {
        backend_for_test(Backend::Sixel, (10, 20));
        assert_eq!(
            describe(Pictures::Auto),
            "the terminal's graphics (Sixel, 256 colors)"
        );
        store(State::Yes(Backend::Iterm2));
        assert_eq!(
            describe(Pictures::Auto),
            "the terminal's graphics (iTerm2's protocol)"
        );
        memory(|m| m.note = Some("a note"));
        assert_eq!(
            describe(Pictures::Auto),
            "the terminal's graphics (iTerm2's protocol; a note)"
        );
        store(State::NoCell);
        assert!(!on());
        assert_eq!(
            describe(Pictures::Auto),
            "half blocks (the terminal did not say the size of its cells)"
        );
        store(State::Flawed);
        assert_eq!(
            describe(Pictures::Auto),
            "half blocks (this terminal's graphics are known to leave marks)"
        );
    }
}
