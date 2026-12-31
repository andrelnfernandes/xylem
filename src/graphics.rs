//! The graphics of the terminal, for the pictures of the viewer
//! (docs/plans/viewer-images-kitty.md): whether this terminal draws an image
//! sent by the Kitty graphics protocol and placed by placeholder cells.
//!
//! Two things must hold together. The terminal is one known to understand the
//! placeholder cells, by its `TERM` (or `TERM_PROGRAM`, see
//! [`known_terminal`]): the query of the protocol does not tell that, and a
//! terminal with the protocol and without them would show a grid of strange
//! characters. And it answers the query. What it answers is input from
//! outside: read within a time and a size, and only compared with the answer
//! expected.
//!
//! The size of a cell in pixels comes from the system when it says it, else
//! from the terminal's answer to `CSI 16 t`: on Windows only that way, since
//! the console does not give the pixels of its window.

use std::io::Write;
use std::time::Duration;

use crate::config::Pictures;
use crate::viewer::image::{self, Part, Picture, Shown, View};

/// What the module remembers. One for the whole program; in the tests, one
/// for each thread, so that a test that turns the graphics on does not turn
/// them on for the others.
#[derive(Clone, Copy)]
struct Memory {
    state: State,
    /// The option wants the terminal's graphics.
    wanted: bool,
    /// The pictures go compressed (`o=z`): the terminal is one known to
    /// take them so, by its name and its version.
    compress: bool,
    /// The size of a cell in pixels as the terminal answered it (`CSI 16 t`),
    /// and the columns and rows of the terminal then: asked again when they
    /// change (a font made larger changes both).
    answered_cell: Option<(u16, u16)>,
    cell_for: (u16, u16),
    /// The picture the terminal holds now, and how it is placed.
    shown: Option<(u64, Plan, Part)>,
    /// A picture was drawn in the frame being made.
    drawn: bool,
    /// The small pictures the terminal holds besides that one (the images
    /// inside the lines of a book), each in a place of its own; the frame
    /// being made, by its number; and whether one was drawn in it.
    small: [Small; SMALL],
    frame: u32,
    small_drawn: bool,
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
    shown: None,
    drawn: false,
    small: [NO_SMALL; SMALL],
    frame: 0,
    small_drawn: false,
};

#[cfg(not(test))]
static MEMORY: std::sync::Mutex<Memory> = std::sync::Mutex::new(EMPTY);

#[cfg(test)]
thread_local! {
    static MEMORY: std::cell::Cell<Memory> = const { std::cell::Cell::new(EMPTY) };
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
    MEMORY.with(|cell| {
        let mut m = cell.get();
        let out = f(&mut m);
        cell.set(m);
        Some(out)
    })
}

/// What is known of the terminal's graphics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Not asked yet.
    Unknown,
    /// Not a terminal known to place a picture by cells: never asked.
    NotKnown,
    /// Asked, and it did not answer that it has the protocol.
    NoAnswer,
    /// It draws pictures: its name.
    Yes(Terminal),
}

/// The terminals known to place a picture by placeholder cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terminal {
    Kitty,
    Ghostty,
}

impl Terminal {
    pub fn name(self) -> &'static str {
        match self {
            Terminal::Kitty => "Kitty",
            Terminal::Ghostty => "Ghostty",
        }
    }
}

fn store(state: State) {
    memory(|m| m.state = state);
}

pub fn state() -> State {
    memory(|m| m.state).unwrap_or(State::Unknown)
}

/// How pictures are drawn, for the information page.
pub fn describe(option: Pictures) -> String {
    match (option, state()) {
        (Pictures::Blocks, _) => "half blocks (the option says so)".into(),
        (_, State::Yes(t)) if compressing() => {
            format!("the terminal's graphics ({}, compressed)", t.name())
        }
        (_, State::Yes(t)) => format!("the terminal's graphics ({})", t.name()),
        (_, State::NoAnswer) => "half blocks (the terminal did not answer for its graphics)".into(),
        (_, State::NotKnown | State::Unknown) => {
            "half blocks (no graphics known in this terminal)".into()
        }
    }
}

/// The terminal this is, when it is one known to place a picture by cells,
/// by the environment `env` reads. Not the terminal inside Xylem, which
/// draws no graphics, nor tmux or screen, which do not pass them on.
///
/// A terminal made on Ghostty's core that finds no terminfo entry of its own
/// gives `TERM=xterm-256color` with `TERM_PROGRAM=ghostty`: noctty on
/// Windows does so when it runs portable. Taken only with that `TERM`, never
/// `screen` or `tmux`, which keep the `TERM_PROGRAM` of the terminal outside.
pub fn known_terminal(env: impl Fn(&str) -> Option<String>) -> Option<Terminal> {
    if env("XY_TERMINAL").is_some() || env("TMUX").is_some() {
        return None;
    }
    match env("TERM")?.as_str() {
        "xterm-kitty" => Some(Terminal::Kitty),
        "xterm-ghostty" => Some(Terminal::Ghostty),
        "xterm-256color" if env("TERM_PROGRAM").as_deref() == Some("ghostty") => {
            Some(Terminal::Ghostty)
        }
        _ => None,
    }
}

/// The number the query carries, and its answer must bring back.
const QUERY_ID: u32 = 31;

/// The most that is read of an answer, and the longest it is waited for:
/// the wait ends as soon as the answer is in, and an answer later than it
/// would be read as keys, so it covers the round trip of a slow ssh.
#[cfg_attr(test, allow(dead_code))]
const MAX_ANSWER: usize = 256;
#[cfg_attr(test, allow(dead_code))]
const WAIT: Duration = Duration::from_secs(1);

/// The query of the protocol (an image of one pixel, sent only to be
/// answered), the request for the terminal's name and version
/// (`XTVERSION`), the size of a cell in pixels (`CSI 16 t`), then the
/// request for the device attributes, which every terminal answers: that
/// answer ends the wait.
fn query() -> String {
    format!("\x1b_Gi={QUERY_ID},s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[>0q\x1b[16t\x1b[c")
}

/// Only the size of a cell, then the device attributes: asked again when the
/// terminal changes its columns or rows.
const CELL_QUERY: &str = "\x1b[16t\x1b[c";

/// The largest side of a cell taken from an answer, in pixels.
const MAX_CELL: u16 = 1024;

/// The size of a cell, width and height in pixels, in the answer to
/// `CSI 16 t` (`ESC [ 6 ; height ; width t`): each from 1 to [`MAX_CELL`].
fn answered_cell(answer: &[u8]) -> Option<(u16, u16)> {
    const START: &[u8] = b"\x1b[6;";
    let at = answer.windows(START.len()).position(|w| w == START)? + START.len();
    let rest = &answer[at..];
    let end = rest.iter().position(|b| *b == b't')?;
    let text = std::str::from_utf8(&rest[..end]).ok()?;
    let (height, width) = text.split_once(';')?;
    let side = |s: &str| {
        (!s.is_empty() && s.len() <= 5 && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u16>().ok())
            .flatten()
            .filter(|n| (1..=MAX_CELL).contains(n))
    };
    Some((side(width)?, side(height)?))
}

/// The longest name and version taken from the answer.
const MAX_VERSION: usize = 64;

/// The terminal's name and version in its answer to `XTVERSION`
/// (`ESC P > | text ESC \`), as `ghostty 1.3.0-dev+0000000` or
/// `kitty(0.35.2)`: only printable ASCII, at most [`MAX_VERSION`] bytes.
fn version(answer: &[u8]) -> Option<&str> {
    const START: &[u8] = b"\x1bP>|";
    let at = answer.windows(START.len()).position(|w| w == START)? + START.len();
    let rest = &answer[at..];
    let end = rest.windows(2).position(|w| w == b"\x1b\\")?;
    let text = &rest[..end];
    (text.len() <= MAX_VERSION && text.iter().all(|b| (0x20..0x7f).contains(b)))
        .then(|| std::str::from_utf8(text).ok())
        .flatten()
}

/// The pictures may go compressed to the terminal that answered `version`,
/// by that answer alone, never by `TERM` (a Ghostty may keep the
/// `xterm-kitty` of an old setup). Kitty (`kitty(0.35.2)`) has taken them
/// so since the protocol began. Ghostty only from 1.4.0: a valid zlib stream
/// brought down 1.3.0-dev on 2026-12-06, and its pull request 14422 fixed
/// that in 1.4.0. The version as semantic versioning: `1.4.0-dev` comes
/// before `1.4.0` (it may be older than the fix), `1.4.1-dev` after; the
/// `+build` is left out. Anything else, or no version: not compressed.
fn compresses(version: Option<&str>) -> bool {
    version.is_some_and(|v| v.starts_with("kitty(") || ghostty_fixed(v))
}

fn ghostty_fixed(version: &str) -> bool {
    let Some(text) = version.strip_prefix("ghostty ") else {
        return false;
    };
    let text = text.split_once('+').map_or(text, |(v, _)| v);
    let (core, pre) = match text.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (text, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    let [a, b, c] = parts.as_slice() else {
        return false;
    };
    let number = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse::<u32>().ok())
            .flatten()
    };
    let (Some(a), Some(b), Some(c)) = (number(a), number(b), number(c)) else {
        return false;
    };
    (a, b, c) > (1, 4, 0) || ((a, b, c) == (1, 4, 0) && pre.is_none())
}

/// The pictures go to the terminal compressed (see [`compresses`]).
pub fn compressing() -> bool {
    memory(|m| m.compress).unwrap_or(false)
}

/// The answer says the terminal has the protocol: the exact sequence, with
/// the number sent.
fn says_ok(answer: &[u8]) -> bool {
    let ok = format!("\x1b_Gi={QUERY_ID};OK\x1b\\");
    answer.windows(ok.len()).any(|w| w == ok.as_bytes())
}

/// The answer to the device attributes is in: `ESC [ ?`, digits and `;`,
/// then `c`.
fn ended(answer: &[u8]) -> bool {
    answer.windows(3).enumerate().any(|(at, w)| {
        w == b"\x1b[?"
            && answer[at + 3..]
                .iter()
                .find(|b| !(b.is_ascii_digit() || **b == b';'))
                == Some(&b'c')
    })
}

/// Asks the terminal, once, when the option wants its graphics and nothing
/// is known yet. Called between two readings of the keys, with the terminal
/// in raw mode: the answer is read here, before the keys are.
pub fn detect(option: Pictures) {
    memory(|m| m.wanted = option == Pictures::Auto);
    if option != Pictures::Auto {
        return;
    }
    match state() {
        State::Unknown => {}
        State::Yes(_) => return refresh_cell(),
        State::NotKnown | State::NoAnswer => return,
    }
    let Some(terminal) = known_terminal(|name| std::env::var(name).ok()) else {
        store(State::NotKnown);
        return;
    };
    match ask(&query()) {
        Some(answer) if says_ok(&answer) => memory(|m| {
            m.state = State::Yes(terminal);
            m.compress = compresses(version(&answer));
            m.answered_cell = answered_cell(&answer);
            m.cell_for = terminal_size();
        }),
        _ => memory(|m| m.state = State::NoAnswer),
    };
}

/// Asks the size of a cell again when it comes from the terminal's answer
/// and the terminal has other columns or rows since: the font may have
/// changed. Nothing when the system says the size, or the terminal never
/// answered it.
fn refresh_cell() {
    let Some((Some(_), before)) = memory(|m| (m.answered_cell, m.cell_for)) else {
        return;
    };
    let now = terminal_size();
    if now == before || system_cell().is_some() {
        return;
    }
    let cell = ask(CELL_QUERY).as_deref().and_then(answered_cell);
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
    (0, 0)
}

/// Pictures go to the terminal as graphics: the option wants it, and the
/// terminal answered that it draws them.
pub fn on() -> bool {
    memory(|m| m.wanted && matches!(m.state, State::Yes(_))).unwrap_or(false)
}

/// Sends `query` and reads the answer, within [`WAIT`] and [`MAX_ANSWER`]
/// bytes. `None` when there is no terminal to ask.
#[cfg(all(unix, not(test)))]
fn ask(query: &str) -> Option<Vec<u8>> {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    use std::io::{IsTerminal, Write};
    use std::os::fd::AsFd;
    use std::time::Instant;

    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    if !stdin.is_terminal() || !stdout.is_terminal() {
        return None;
    }
    if stdout.write_all(query.as_bytes()).is_err() || stdout.flush().is_err() {
        return None;
    }
    let until = Instant::now() + WAIT;
    let mut answer = Vec::new();
    while answer.len() < MAX_ANSWER && !ended(&answer) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let timeout = PollTimeout::try_from(left).unwrap_or(PollTimeout::ZERO);
        let mut fds = [PollFd::new(stdin.as_fd(), PollFlags::POLLIN)];
        if !matches!(poll(&mut fds, timeout), Ok(n) if n > 0) {
            break;
        }
        let mut buf = [0u8; 64];
        let room = (MAX_ANSWER - answer.len()).min(buf.len());
        match nix::unistd::read(&stdin, &mut buf[..room]) {
            Ok(n) if n > 0 => answer.extend_from_slice(&buf[..n]),
            _ => break,
        }
    }
    Some(answer)
}

/// As the one for Unix, through the console: the answer comes in as key
/// records, and whole only while the console gives the input as VT
/// sequences (`ENABLE_VIRTUAL_TERMINAL_INPUT`); without that, noctty's
/// ConPTY turns it into one Alt+`\` key and drops the rest. The mode is
/// turned on for the wait alone, and the one crossterm set is put back.
#[cfg(all(windows, not(test)))]
fn ask(query: &str) -> Option<Vec<u8>> {
    use std::io::{IsTerminal, Write};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Console::{
        ENABLE_VIRTUAL_TERMINAL_INPUT, GetConsoleMode, GetStdHandle, STD_INPUT_HANDLE,
        SetConsoleMode,
    };

    let mut stdout = std::io::stdout();
    if !std::io::stdin().is_terminal() || !stdout.is_terminal() {
        return None;
    }
    // SAFETY: GetStdHandle takes a constant and returns a handle or null.
    let input = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
    if input.is_null() || input == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut mode = 0;
    // SAFETY: `input` is the console's input handle (stdin is a terminal),
    // and `mode` a valid place for its mode.
    if unsafe { GetConsoleMode(input, &mut mode) } == 0 {
        return None;
    }
    // SAFETY: as above; only a flag is added to the mode read.
    if unsafe { SetConsoleMode(input, mode | ENABLE_VIRTUAL_TERMINAL_INPUT) } == 0 {
        return None;
    }
    let answer = (stdout.write_all(query.as_bytes()).is_ok() && stdout.flush().is_ok())
        .then(|| read_console(input));
    // SAFETY: as above; the mode read before goes back.
    unsafe { SetConsoleMode(input, mode) };
    answer
}

/// Reads the answer from the console's key records, within [`WAIT`] and
/// [`MAX_ANSWER`] bytes: the character of each key pressed, ASCII only
/// (every answer asked for is ASCII).
#[cfg(all(windows, not(test)))]
fn read_console(input: windows_sys::Win32::Foundation::HANDLE) -> Vec<u8> {
    use std::time::Instant;
    use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
    use windows_sys::Win32::System::Console::{INPUT_RECORD, KEY_EVENT, ReadConsoleInputW};
    use windows_sys::Win32::System::Threading::WaitForSingleObject;

    let until = Instant::now() + WAIT;
    let mut answer = Vec::new();
    let mut records = [INPUT_RECORD::default(); 64];
    while answer.len() < MAX_ANSWER && !ended(&answer) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        let ms = u32::try_from(left.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: `input` is a valid console input handle; the wait only
        // tells whether records are there.
        if unsafe { WaitForSingleObject(input, ms) } != WAIT_OBJECT_0 {
            break;
        }
        let mut read = 0u32;
        // SAFETY: `records` has room for the count given, and `read` gets
        // how many were filled. The handle is signaled, so this does not
        // block.
        let ok = unsafe {
            ReadConsoleInputW(input, records.as_mut_ptr(), records.len() as u32, &mut read)
        };
        if ok == 0 {
            break;
        }
        for record in records.iter().take(read as usize) {
            if u32::from(record.EventType) != KEY_EVENT {
                continue;
            }
            // SAFETY: the event is a key event, by its type.
            let key = unsafe { record.Event.KeyEvent };
            // SAFETY: both fields of the union are plain integers.
            let c = unsafe { key.uChar.UnicodeChar };
            if key.bKeyDown == 0 || c == 0 || c >= 0x80 {
                continue;
            }
            for _ in 0..key.wRepeatCount.max(1) {
                if answer.len() < MAX_ANSWER {
                    answer.push(c as u8);
                }
            }
        }
    }
    answer
}

/// A test has no terminal to ask: it says nothing.
#[cfg(any(test, not(any(unix, windows))))]
fn ask(_query: &str) -> Option<Vec<u8>> {
    None
}

/// The number of the one image Xylem keeps in the terminal. It goes in the
/// color of each placeholder cell, so it fits in 24 bits.
const IMAGE_ID: u32 = 0x58_59_4c;

/// The color of a placeholder cell: the number of the image.
pub const IMAGE_COLOR: [u8; 3] = [
    (IMAGE_ID >> 16) as u8,
    (IMAGE_ID >> 8) as u8,
    IMAGE_ID as u8,
];

/// The character of a placeholder cell.
const PLACEHOLDER: char = '\u{10EEEE}';

/// The marks that say a row or a column of the image in a placeholder cell,
/// in order: the table of the protocol (`rowcolumn-diacritics.txt`).
#[rustfmt::skip]
const DIACRITICS: [char; 297] = [
    '\u{305}', '\u{30D}', '\u{30E}', '\u{310}', '\u{312}', '\u{33D}', '\u{33E}', '\u{33F}', '\u{346}',
    '\u{34A}', '\u{34B}', '\u{34C}', '\u{350}', '\u{351}', '\u{352}', '\u{357}', '\u{35B}', '\u{363}',
    '\u{364}', '\u{365}', '\u{366}', '\u{367}', '\u{368}', '\u{369}', '\u{36A}', '\u{36B}', '\u{36C}',
    '\u{36D}', '\u{36E}', '\u{36F}', '\u{483}', '\u{484}', '\u{485}', '\u{486}', '\u{487}', '\u{592}',
    '\u{593}', '\u{594}', '\u{595}', '\u{597}', '\u{598}', '\u{599}', '\u{59C}', '\u{59D}', '\u{59E}',
    '\u{59F}', '\u{5A0}', '\u{5A1}', '\u{5A8}', '\u{5A9}', '\u{5AB}', '\u{5AC}', '\u{5AF}', '\u{5C4}',
    '\u{610}', '\u{611}', '\u{612}', '\u{613}', '\u{614}', '\u{615}', '\u{616}', '\u{617}', '\u{657}',
    '\u{658}', '\u{659}', '\u{65A}', '\u{65B}', '\u{65D}', '\u{65E}', '\u{6D6}', '\u{6D7}', '\u{6D8}',
    '\u{6D9}', '\u{6DA}', '\u{6DB}', '\u{6DC}', '\u{6DF}', '\u{6E0}', '\u{6E1}', '\u{6E2}', '\u{6E4}',
    '\u{6E7}', '\u{6E8}', '\u{6EB}', '\u{6EC}', '\u{730}', '\u{732}', '\u{733}', '\u{735}', '\u{736}',
    '\u{73A}', '\u{73D}', '\u{73F}', '\u{740}', '\u{741}', '\u{743}', '\u{745}', '\u{747}', '\u{749}',
    '\u{74A}', '\u{7EB}', '\u{7EC}', '\u{7ED}', '\u{7EE}', '\u{7EF}', '\u{7F0}', '\u{7F1}', '\u{7F3}',
    '\u{816}', '\u{817}', '\u{818}', '\u{819}', '\u{81B}', '\u{81C}', '\u{81D}', '\u{81E}', '\u{81F}',
    '\u{820}', '\u{821}', '\u{822}', '\u{823}', '\u{825}', '\u{826}', '\u{827}', '\u{829}', '\u{82A}',
    '\u{82B}', '\u{82C}', '\u{82D}', '\u{951}', '\u{953}', '\u{954}', '\u{F82}', '\u{F83}', '\u{F86}',
    '\u{F87}', '\u{135D}', '\u{135E}', '\u{135F}', '\u{17DD}', '\u{193A}', '\u{1A17}', '\u{1A75}', '\u{1A76}',
    '\u{1A77}', '\u{1A78}', '\u{1A79}', '\u{1A7A}', '\u{1A7B}', '\u{1A7C}', '\u{1B6B}', '\u{1B6D}', '\u{1B6E}',
    '\u{1B6F}', '\u{1B70}', '\u{1B71}', '\u{1B72}', '\u{1B73}', '\u{1CD0}', '\u{1CD1}', '\u{1CD2}', '\u{1CDA}',
    '\u{1CDB}', '\u{1CE0}', '\u{1DC0}', '\u{1DC1}', '\u{1DC3}', '\u{1DC4}', '\u{1DC5}', '\u{1DC6}', '\u{1DC7}',
    '\u{1DC8}', '\u{1DC9}', '\u{1DCB}', '\u{1DCC}', '\u{1DD1}', '\u{1DD2}', '\u{1DD3}', '\u{1DD4}', '\u{1DD5}',
    '\u{1DD6}', '\u{1DD7}', '\u{1DD8}', '\u{1DD9}', '\u{1DDA}', '\u{1DDB}', '\u{1DDC}', '\u{1DDD}', '\u{1DDE}',
    '\u{1DDF}', '\u{1DE0}', '\u{1DE1}', '\u{1DE2}', '\u{1DE3}', '\u{1DE4}', '\u{1DE5}', '\u{1DE6}', '\u{1DFE}',
    '\u{20D0}', '\u{20D1}', '\u{20D4}', '\u{20D5}', '\u{20D6}', '\u{20D7}', '\u{20DB}', '\u{20DC}', '\u{20E1}',
    '\u{20E7}', '\u{20E9}', '\u{20F0}', '\u{2CEF}', '\u{2CF0}', '\u{2CF1}', '\u{2DE0}', '\u{2DE1}', '\u{2DE2}',
    '\u{2DE3}', '\u{2DE4}', '\u{2DE5}', '\u{2DE6}', '\u{2DE7}', '\u{2DE8}', '\u{2DE9}', '\u{2DEA}', '\u{2DEB}',
    '\u{2DEC}', '\u{2DED}', '\u{2DEE}', '\u{2DEF}', '\u{2DF0}', '\u{2DF1}', '\u{2DF2}', '\u{2DF3}', '\u{2DF4}',
    '\u{2DF5}', '\u{2DF6}', '\u{2DF7}', '\u{2DF8}', '\u{2DF9}', '\u{2DFA}', '\u{2DFB}', '\u{2DFC}', '\u{2DFD}',
    '\u{2DFE}', '\u{2DFF}', '\u{A66F}', '\u{A67C}', '\u{A67D}', '\u{A6F0}', '\u{A6F1}', '\u{A8E0}', '\u{A8E1}',
    '\u{A8E2}', '\u{A8E3}', '\u{A8E4}', '\u{A8E5}', '\u{A8E6}', '\u{A8E7}', '\u{A8E8}', '\u{A8E9}', '\u{A8EA}',
    '\u{A8EB}', '\u{A8EC}', '\u{A8ED}', '\u{A8EE}', '\u{A8EF}', '\u{A8F0}', '\u{A8F1}', '\u{AAB0}', '\u{AAB2}',
    '\u{AAB3}', '\u{AAB7}', '\u{AAB8}', '\u{AABE}', '\u{AABF}', '\u{AAC1}', '\u{FE20}', '\u{FE21}', '\u{FE22}',
    '\u{FE23}', '\u{FE24}', '\u{FE25}', '\u{FE26}', '\u{10A0F}', '\u{10A38}', '\u{1D185}', '\u{1D186}', '\u{1D187}',
    '\u{1D188}', '\u{1D189}', '\u{1D1AA}', '\u{1D1AB}', '\u{1D1AC}', '\u{1D1AD}', '\u{1D242}', '\u{1D243}', '\u{1D244}',
];

/// The most cells a picture takes each way: the rows and columns the
/// protocol can number.
pub const MOST_CELLS: usize = DIACRITICS.len();

/// A placeholder cell: the terminal draws in it the part of the image at
/// this row and column of its placement. Each cell says both, so one that a
/// menu uncovers needs no neighbor to know its place.
pub fn placeholder(col: u16, row: u16) -> String {
    let mark = |n: u16| DIACRITICS[usize::from(n).min(DIACRITICS.len() - 1)];
    [PLACEHOLDER, mark(row), mark(col)].iter().collect()
}

/// How a picture is placed in a frame of cells: where, the cells it takes,
/// the size it is shown at in pixels and the size of those cells in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub x: u16,
    pub y: u16,
    pub cols: u16,
    pub rows: u16,
    /// The picture, made smaller if it must be, never larger.
    pub width: u32,
    pub height: u32,
    /// What is sent: the cells whole, with the picture in the middle.
    pub canvas: (u32, u32),
}

/// Places a picture of `size` pixels in a frame of `area` cells of `cell`
/// pixels each: whole, with its proportions, in the middle, never larger than
/// it is. `None` with no room or no pixels.
pub fn plan(size: (u32, u32), area: (u16, u16), cell: (u16, u16)) -> Option<Plan> {
    let most = DIACRITICS.len() as u16;
    let (cols, rows) = (area.0.min(most), area.1.min(most));
    let (cw, ch) = (u32::from(cell.0), u32::from(cell.1));
    if size.0 == 0 || size.1 == 0 || cols == 0 || rows == 0 || cw == 0 || ch == 0 {
        return None;
    }
    let (room_w, room_h) = (u32::from(cols) * cw, u32::from(rows) * ch);
    let (width, height) = if size.0 <= room_w && size.1 <= room_h {
        size
    } else {
        let (sw, sh) = (u64::from(size.0), u64::from(size.1));
        let (rw, rh) = (u64::from(room_w), u64::from(room_h));
        if sw * rh >= sh * rw {
            (room_w, ((sh * rw + sw / 2) / sw).clamp(1, rh) as u32)
        } else {
            (((sw * rh + sh / 2) / sh).clamp(1, rw) as u32, room_h)
        }
    };
    let (c, r) = (width.div_ceil(cw), height.div_ceil(ch));
    Some(Plan {
        x: (area.0 - c as u16) / 2,
        y: (area.1 - r as u16) / 2,
        cols: c as u16,
        rows: r as u16,
        width,
        height,
        canvas: (c * cw, r * ch),
    })
}

/// The picture at the size of `plan`, in the middle of a transparent canvas
/// of whole cells: the terminal then shows each pixel as one of its own.
fn canvas(picture: &Picture, plan: &Plan, part: Part) -> Vec<u8> {
    let (w, h) = (plan.width as usize, plan.height as usize);
    let (cw, ch) = (plan.canvas.0 as usize, plan.canvas.1 as usize);
    let (kw, kh) = picture.size();
    // The whole picture is resampled with a filter that keeps text sharp; a
    // part of it, by the mean, and enlarged with its pixels as they are.
    let scaled = if part == (0, 0, kw, kh) {
        picture.scaled(plan.width, plan.height)
    } else {
        picture.sample(part, (plan.width, plan.height))
    };
    let mut out = vec![0u8; cw * ch * 4];
    let (left, top) = ((cw - w) / 2, (ch - h) / 2);
    for y in 0..h {
        let from = y * w * 4;
        let to = ((top + y) * cw + left) * 4;
        out[to..to + w * 4].copy_from_slice(&scaled[from..from + w * 4]);
    }
    out
}

/// Bytes of an image in each sequence, before base64: 4096 characters after.
const CHUNK: usize = 3072;

/// Sends an image of `size` pixels in RGBA to the terminal, in the sequence
/// itself (never as the path of a file), and makes a virtual placement of it
/// over `cols` by `rows` cells, which the placeholder cells then show. An
/// image sent before under the same number is replaced.
///
/// The pixels go compressed (`o=z`) only to a terminal known to take them
/// so (see [`compresses`]): a valid zlib stream made here brought down
/// Ghostty 1.3.0-dev on 2026-12-06 as soon as it arrived, and a terminal
/// that dies takes every window of the user with it.
fn transmit(
    out: &mut impl Write,
    rgba: &[u8],
    size: (u32, u32),
    cells: (u16, u16),
) -> std::io::Result<()> {
    transmit_as(out, IMAGE_ID, rgba, size, cells)
}

/// As [`transmit`], for the image of number `id`.
fn transmit_as(
    out: &mut impl Write,
    id: u32,
    rgba: &[u8],
    size: (u32, u32),
    (cols, rows): (u16, u16),
) -> std::io::Result<()> {
    let zipped;
    let (data, how) = if compressing() {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(rgba)?;
        zipped = z.finish()?;
        (zipped.as_slice(), "o=z,")
    } else {
        (rgba, "")
    };
    let mut chunks = data.chunks(CHUNK).peekable();
    let mut first = true;
    while let Some(chunk) = chunks.next() {
        let more = u8::from(chunks.peek().is_some());
        if first {
            write!(
                out,
                "\x1b_Gq=2,i={id},p=1,a=T,U=1,f=32,t=d,{how}s={},v={},c={cols},r={rows},m={more};",
                size.0, size.1
            )?;
            first = false;
        } else {
            write!(out, "\x1b_Gq=2,m={more};")?;
        }
        out.write_all(data_encoding::BASE64.encode(chunk).as_bytes())?;
        out.write_all(b"\x1b\\")?;
    }
    out.flush()
}

/// Takes the image, and its placements, out of the terminal.
fn delete(out: &mut impl Write) -> std::io::Result<()> {
    delete_as(out, IMAGE_ID)
}

/// As [`delete`], for the image of number `id`.
fn delete_as(out: &mut impl Write, id: u32) -> std::io::Result<()> {
    write!(out, "\x1b_Gq=2,a=d,d=I,i={id}\x1b\\")?;
    out.flush()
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

/// Shows a small picture with the terminal's graphics, besides the one of
/// the viewer: `rgba` is its pixels, `size` by `size`, to fill `cells`
/// whole, and `key` (never 0) tells it from the others. It is sent the
/// first time, into a place of its own; while it is drawn in each frame the
/// terminal keeps it. Gives the color of its placeholder cells (see
/// [`placeholder`]); `None` when the graphics are off, or every place holds
/// a picture drawn in this frame.
pub fn show_small(key: u64, rgba: &[u8], size: (u32, u32), cells: (u16, u16)) -> Option<[u8; 3]> {
    if !on() {
        return None;
    }
    #[cfg(not(test))]
    return show_small_to(&mut std::io::stdout(), key, rgba, size, cells);
    #[cfg(test)]
    show_small_to(&mut std::io::sink(), key, rgba, size, cells)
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

/// The size of a cell in pixels, as the system says it, else as the
/// terminal answered it; `None` when neither says, and the proportions of a
/// picture cannot be kept then.
#[cfg_attr(test, allow(dead_code))]
fn cell_size() -> Option<(u16, u16)> {
    system_cell().or_else(|| memory(|m| m.answered_cell).flatten())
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

/// Shows `picture` with the terminal's graphics in a frame of `area` cells,
/// whole or the part `view` asks for: sends it when the terminal does not
/// hold it placed so already, and gives the cells to fill with placeholders
/// and what of the picture shows. `None` when the picture goes in half
/// blocks: the graphics are off, or the size of a cell is not known.
pub fn show(picture: &Picture, area: (u16, u16), view: View) -> Option<(Plan, Shown)> {
    if !on() {
        return None;
    }
    #[cfg(not(test))]
    return show_with(&mut std::io::stdout(), picture, area, cell_size()?, view);
    // A test has no terminal: the cells are of the size it says, and what
    // would be sent goes nowhere.
    #[cfg(test)]
    show_with(&mut std::io::sink(), picture, area, TEST_CELL.get()?, view)
}

#[cfg(test)]
thread_local! {
    static TEST_CELL: std::cell::Cell<Option<(u16, u16)>> = const { std::cell::Cell::new(None) };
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
    memory(|m| {
        m.state = State::Yes(Terminal::Ghostty);
        m.wanted = true;
    });
    TEST_CELL.set(Some(cell));
}

/// Where a picture of `original` pixels, kept at `kept`, goes in a frame of
/// `area` cells of `cell` pixels with `view`: what of it shows, and the plan
/// of the cells.
pub fn place(
    original: (u32, u32),
    kept: (u32, u32),
    area: (u16, u16),
    cell: (u16, u16),
    view: View,
) -> Option<(Plan, Shown)> {
    // The frame in pixels, of no more cells than the protocol can number.
    let most = DIACRITICS.len() as u16;
    let frame = (
        u32::from(area.0.min(most)) * u32::from(cell.0),
        u32::from(area.1.min(most)) * u32::from(cell.1),
    );
    if original.0 == 0 || original.1 == 0 {
        return None;
    }
    // Whole, the picture is never made larger than it is.
    let fit = (f64::from(frame.0) / f64::from(original.0))
        .min(f64::from(frame.1) / f64::from(original.1))
        .min(1.0);
    let shown = image::layout(original, kept, frame, fit, view)?;
    Some((plan(shown.out, area, cell)?, shown))
}

/// The size a picture of `original` pixels, kept at `kept`, is sent at when
/// it shows whole in `area` cells of `cell` pixels: what
/// [`Picture::prepare`] makes beforehand.
pub fn whole_size(
    original: (u32, u32),
    kept: (u32, u32),
    area: (u16, u16),
    cell: (u16, u16),
) -> Option<(u32, u32)> {
    let (plan, _) = place(original, kept, area, cell, View::default())?;
    Some((plan.width, plan.height))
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
    });
}

/// After a frame is drawn: if no picture was in it, the terminal lets go of
/// the one it holds (the viewer closed, went to another file or to the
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
}

/// On the way out, and in a panic: the terminal lets go of the picture.
pub fn forget() {
    forget_to(&mut std::io::stdout());
}

fn forget_to(out: &mut impl Write) {
    forget_shown(out);
    forget_small(out);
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
    use super::*;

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
        store(State::Yes(Terminal::Ghostty));
        assert_eq!(state(), State::Yes(Terminal::Ghostty));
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
        assert_eq!(state(), State::Yes(Terminal::Ghostty));
        detect(Pictures::Auto);
        assert!(on());
        store(State::Unknown);
        detect(Pictures::Blocks);
        assert_eq!(state(), State::Unknown);
    }

    use crate::viewer::image::{self as pictures, Format};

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
        assert_eq!(show_small(5, &rgba, (1, 1), (1, 1)), None);
        assert_eq!(cell(), None);
    }

    #[test]
    fn with_the_graphics_off_nothing_is_shown_through_them() {
        assert!(!on());
        assert_eq!(show(&picture(8, 8), (20, 10), View::default()), None);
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
