//! What the terminal is asked and what it answers: the query, the reading of
//! the answer within a time and a size, and what is taken from it. The answer
//! is input from outside: only compared with the forms expected.

use std::time::Duration;

/// The number the query carries, and its answer must bring back.
pub(super) const QUERY_ID: u32 = 31;

/// The most that is read of an answer, and the longest it is waited for:
/// the wait ends as soon as the answer is in, and an answer later than it
/// would be read as keys, so it covers the round trip of a slow ssh.
#[cfg_attr(test, allow(dead_code))]
pub(super) const MAX_ANSWER: usize = 256;
#[cfg_attr(test, allow(dead_code))]
pub(super) const WAIT: Duration = Duration::from_secs(1);

/// The query of the protocol (an image of one pixel, sent only to be
/// answered), the request for the terminal's name and version
/// (`XTVERSION`), the size of a cell in pixels (`CSI 16 t`), then the
/// request for the device attributes, which every terminal answers: that
/// answer ends the wait.
pub(super) fn query() -> String {
    format!("\x1b_Gi={QUERY_ID},s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[>0q\x1b[16t\x1b[c")
}

/// Only the size of a cell, then the device attributes: asked again when the
/// terminal changes its columns or rows.
pub(super) const CELL_QUERY: &str = "\x1b[16t\x1b[c";

/// The largest side of a cell taken from an answer, in pixels.
pub(super) const MAX_CELL: u16 = 1024;

/// The size of a cell, width and height in pixels, in the answer to
/// `CSI 16 t` (`ESC [ 6 ; height ; width t`): each from 1 to [`MAX_CELL`].
pub(super) fn answered_cell(answer: &[u8]) -> Option<(u16, u16)> {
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
pub(super) const MAX_VERSION: usize = 64;

/// The terminal's name and version in its answer to `XTVERSION`
/// (`ESC P > | text ESC \`), as `ghostty 1.3.0-dev+0000000` or
/// `kitty(0.35.2)`: only printable ASCII, at most [`MAX_VERSION`] bytes.
pub(super) fn version(answer: &[u8]) -> Option<&str> {
    const START: &[u8] = b"\x1bP>|";
    let at = answer.windows(START.len()).position(|w| w == START)? + START.len();
    let rest = &answer[at..];
    let end = rest.windows(2).position(|w| w == b"\x1b\\")?;
    let text = &rest[..end];
    (text.len() <= MAX_VERSION && text.iter().all(|b| (0x20..0x7f).contains(b)))
        .then(|| std::str::from_utf8(text).ok())
        .flatten()
}

/// The answer says the terminal has the protocol: the exact sequence, with
/// the number sent.
pub(super) fn says_ok(answer: &[u8]) -> bool {
    let ok = format!("\x1b_Gi={QUERY_ID};OK\x1b\\");
    answer.windows(ok.len()).any(|w| w == ok.as_bytes())
}

/// The answer to the device attributes is in: `ESC [ ?`, digits and `;`,
/// then `c`.
pub(super) fn ended(answer: &[u8]) -> bool {
    answer.windows(3).enumerate().any(|(at, w)| {
        w == b"\x1b[?"
            && answer[at + 3..]
                .iter()
                .find(|b| !(b.is_ascii_digit() || **b == b';'))
                == Some(&b'c')
    })
}

/// Sends `query` and reads the answer, within [`WAIT`] and [`MAX_ANSWER`]
/// bytes. `None` when there is no terminal to ask.
#[cfg(all(unix, not(test)))]
pub(super) fn ask(query: &str) -> Option<Vec<u8>> {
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
///
/// The question is written only to a console that reads escape sequences
/// in its output (`ENABLE_VIRTUAL_TERMINAL_PROCESSING`): the classic console
/// under `cmd` has that off, shows the question as text and answers nothing
/// (seen in conhost on Windows 11, 2027-01-02). It is turned on for the
/// question and put back; a console that refuses it is not asked.
#[cfg(all(windows, not(test)))]
pub(super) fn ask(query: &str) -> Option<Vec<u8>> {
    use std::io::{IsTerminal, Write};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Console::{
        ENABLE_VIRTUAL_TERMINAL_INPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode,
        GetStdHandle, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetConsoleMode,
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
    // SAFETY: GetStdHandle takes a constant and returns a handle or null.
    let output = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    if output.is_null() || output == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut out_mode = 0;
    // SAFETY: `output` is the console's output handle (stdout is a
    // terminal), and `out_mode` a valid place for its mode.
    if unsafe { GetConsoleMode(output, &mut out_mode) } == 0 {
        return None;
    }
    let reads_sequences = out_mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0;
    // SAFETY: as above; only a flag is added to the mode read.
    if !reads_sequences
        && unsafe { SetConsoleMode(output, out_mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) } == 0
    {
        return None;
    }
    // SAFETY: as for the output; only a flag is added to the mode read.
    let answer = if unsafe { SetConsoleMode(input, mode | ENABLE_VIRTUAL_TERMINAL_INPUT) } == 0 {
        None
    } else {
        let answer = (stdout.write_all(query.as_bytes()).is_ok() && stdout.flush().is_ok())
            .then(|| read_console(input));
        // SAFETY: as above; the mode read before goes back.
        unsafe { SetConsoleMode(input, mode) };
        answer
    };
    if !reads_sequences {
        // SAFETY: as above; the mode read before goes back.
        unsafe { SetConsoleMode(output, out_mode) };
    }
    answer
}

/// Reads the answer from the console's key records, within [`WAIT`] and
/// [`MAX_ANSWER`] bytes: the character of each key pressed, ASCII only
/// (every answer asked for is ASCII).
#[cfg(all(windows, not(test)))]
pub(super) fn read_console(input: windows_sys::Win32::Foundation::HANDLE) -> Vec<u8> {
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
pub(super) fn ask(_query: &str) -> Option<Vec<u8>> {
    None
}

/// What is asked of a terminal that is not known to speak Kitty's protocol:
/// its name and version, the size of a cell (`CSI 16 t`, and iTerm2's own
/// question, which only a terminal with iTerm2's image protocol answers),
/// then the device attributes, which end the wait. A terminal ignores what
/// it does not know. Kitty's query is not among them: some terminals would
/// show it on the screen.
pub(super) const GENERAL_QUERY: &str = "\x1b[>0q\x1b[16t\x1b]1337;ReportCellSize\x1b\\\x1b[c";

/// The size of a cell again, for a terminal with iTerm2's protocol: both
/// questions, as at the start (see `choose::iterm_cell`).
pub(super) const ITERM_CELL_QUERY: &str = "\x1b[16t\x1b]1337;ReportCellSize\x1b\\\x1b[c";

/// Kitty's question for one feature of its protocol, the placeholder cells
/// (`e=T,U=1`, in Kitty since 0.50.0), then the device attributes. Only for
/// `xy --graphics`, which shows what comes back: which terminals answer it
/// is what will say whether it can take the place of the list of terminals
/// known to have those cells (docs/plans/terminal-graphics-plan.md, step 9).
pub(super) const PLACEHOLDER_QUERY: &str = "\x1b_Ga=q,i=32,e=T,U=1\x1b\\\x1b[c";

/// What `answer` says to [`PLACEHOLDER_QUERY`]: `Some(true)` when the
/// terminal answers for the feature and repeats `U=1` with `OK`,
/// `Some(false)` when it answers without it, `None` when it does not answer
/// that question at all.
pub(super) fn placeholders(answer: &[u8]) -> Option<bool> {
    const START: &[u8] = b"\x1b_Gi=32";
    let at = answer.windows(START.len()).position(|w| w == START)? + START.len();
    let rest = &answer[at..];
    let end = rest.windows(2).position(|w| w == b"\x1b\\")?;
    let text = std::str::from_utf8(&rest[..end]).ok()?;
    let (keys, message) = text.split_once(';').unwrap_or((text, ""));
    let has = |key: &str| keys.split(',').any(|k| k == key);
    Some(has("e=T") && has("U=1") && message == "OK")
}

/// What a terminal said of itself, read from its answer: each field only
/// from the exact form expected, with a ceiling on every number.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// It answered Kitty's query with `OK`.
    pub kitty: bool,
    /// Its device attributes have `4` (Sixel) after the first number.
    pub sixel: bool,
    /// It answered iTerm2's question for the size of a cell: the cell in
    /// pixels (points times the scale).
    pub iterm2: Option<(u16, u16)>,
    /// The size of a cell it answered to `CSI 16 t`.
    pub cell: Option<(u16, u16)>,
    /// Its name and version.
    pub version: Option<String>,
    /// The device attributes came: the terminal answers at all.
    pub answered: bool,
}

/// Reads `answer` (see [`Capabilities`]).
pub(super) fn capabilities(answer: &[u8]) -> Capabilities {
    Capabilities {
        kitty: says_ok(answer),
        sixel: has_sixel(answer),
        iterm2: report_cell(answer),
        cell: answered_cell(answer),
        version: version(answer).map(str::to_string),
        answered: ended(answer),
    }
}

/// The numbers of the first answer to the device attributes in `answer`
/// (`ESC [ ? n ; n ... c`).
fn attributes(answer: &[u8]) -> Option<&[u8]> {
    const START: &[u8] = b"\x1b[?";
    let mut from = 0;
    while let Some(at) = answer[from..].windows(3).position(|w| w == START) {
        let start = from + at + 3;
        let rest = &answer[start..];
        let len = rest
            .iter()
            .position(|b| !(b.is_ascii_digit() || *b == b';'))?;
        if rest[len] == b'c' {
            return Some(&rest[..len]);
        }
        from = start;
    }
    None
}

/// The device attributes say the terminal draws Sixel: a `4` after the first
/// number, which is the kind of terminal (a VT132 answers `?4;6c`).
pub(super) fn has_sixel(answer: &[u8]) -> bool {
    attributes(answer)
        .is_some_and(|numbers| numbers.split(|b| *b == b';').skip(1).any(|n| n == b"4"))
}

/// The size of a cell in pixels in the answer to iTerm2's question
/// (`ESC ] 1337 ; ReportCellSize = height ; width [; scale]`, ended by BEL or
/// `ESC \`): height and width in points, each from 1 to [`MAX_CELL`], and the
/// pixels to a point, from 1 to 4 (1 when it is not said).
pub(super) fn report_cell(answer: &[u8]) -> Option<(u16, u16)> {
    const START: &[u8] = b"\x1b]1337;ReportCellSize=";
    let at = answer.windows(START.len()).position(|w| w == START)? + START.len();
    let rest = &answer[at..];
    let end = rest.iter().position(|b| *b == 0x07 || *b == 0x1b)?;
    if rest[end] == 0x1b && rest.get(end + 1) != Some(&b'\\') {
        return None;
    }
    let text = std::str::from_utf8(&rest[..end]).ok()?;
    let number = |s: &str| {
        let plain = !s.is_empty()
            && s.len() <= 8
            && s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            && s.bytes().filter(|b| *b == b'.').count() <= 1
            && s.bytes().any(|b| b.is_ascii_digit());
        plain.then(|| s.parse::<f32>().ok()).flatten()
    };
    let parts: Vec<&str> = text.split(';').collect();
    let (height, width, scale) = match parts.as_slice() {
        [h, w] => (number(h)?, number(w)?, 1.0),
        [h, w, s] => (number(h)?, number(w)?, number(s)?),
        _ => return None,
    };
    let most = f32::from(MAX_CELL);
    if !(1.0..=most).contains(&height) || !(1.0..=most).contains(&width) {
        return None;
    }
    if !(1.0..=4.0).contains(&scale) {
        return None;
    }
    let pixels = |points: f32| ((points * scale).floor() as u16).clamp(1, MAX_CELL);
    Some((pixels(width), pixels(height)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Windows Terminal answers to the device attributes (its source,
    /// `AdaptDispatch::DeviceAttributes`, read on 2027-01-01).
    const WINDOWS_TERMINAL: &[u8] = b"\x1b[6;20;10t\x1b[?61;4;6;7;14;21;22;23;24;28;32;42c";

    #[test]
    fn sixel_is_the_4_after_the_first_number_of_the_device_attributes() {
        assert!(has_sixel(WINDOWS_TERMINAL));
        assert!(has_sixel(b"\x1b[?62;4;22c"));
        assert!(has_sixel(b"\x1b[?62;22;4c"));
        assert!(has_sixel(b"\x1bP>|foot(1.20.1)\x1b\\\x1b[?62;4;22;28c"));
        for none in [
            &b""[..],
            // The kind of terminal, not Sixel: a VT132.
            b"\x1b[?4;6c",
            b"\x1b[?4c",
            // Ghostty and Noctty, and the terminal of VS Code.
            b"\x1b[?62;22;52c",
            b"\x1b[?1;2c",
            b"\x1b[?62;14;44c",
            b"\x1b[?62;4;22",
            b"\x1b[62;4;22c",
            b"\x1b[?62;4x;22c",
            // The size of a cell is no device attribute.
            b"\x1b[6;4;4t",
        ] {
            assert!(!has_sixel(none), "{none:?}");
        }
        // Something else that starts the same way, before the real one.
        assert!(has_sixel(b"\x1b[?2026;2$y\x1b[?61;4c"));
    }

    #[test]
    fn what_windows_11_answered_is_read() {
        // Windows Terminal 1.25.3551 on Windows 11 25H2, copied on 2027-01-02:
        // Sixel, cells of 10 by 20, no name.
        let caps = capabilities(b"\x1b[6;20;10t\x1b[?61;4;6;7;14;21;22;23;24;28;32;42;52c");
        assert!(caps.answered && caps.sixel && !caps.kitty);
        assert_eq!(
            (caps.cell, caps.iterm2, caps.version),
            (Some((10, 20)), None, None)
        );
        // The classic console (conhost) of the same system: no Sixel, no cell.
        let caps = capabilities(b"\x1b[?61;1;6;7;21;22;23;24;28;32;42;52c");
        assert!(caps.answered && !caps.sixel);
        assert_eq!(caps.cell, None);
    }

    #[test]
    fn wezterm_on_linux_gives_two_sizes_a_pixel_apart() {
        // Its answer in a flatpak on Ubuntu 26.04, copied on 2027-01-02.
        let answer = b"\x1bP>|WezTerm 20240203-110809-5046fc22\x1b\\\x1b[6;22;10t\x1b]1337;ReportCellSize=16.5;7.5;1.3\x1b\\\x1b[?65;4;6;18;22c";
        let caps = capabilities(answer);
        assert_eq!((caps.iterm2, caps.cell), (Some((9, 21)), Some((10, 22))));
        assert!(caps.sixel && caps.answered);
    }

    #[test]
    fn the_cell_of_iterm2_is_points_times_the_scale() {
        let st = |text: &str| format!("\x1b]1337;ReportCellSize={text}\x1b\\").into_bytes();
        assert_eq!(report_cell(&st("17.0;8.0")), Some((8, 17)));
        assert_eq!(report_cell(&st("17.5;8.25;2.0")), Some((16, 35)));
        assert_eq!(report_cell(&st("17;8;2")), Some((16, 34)));
        assert_eq!(
            report_cell(b"\x1b]1337;ReportCellSize=20;10\x07\x1b[?62;4c"),
            Some((10, 20))
        );
        for hostile in [
            "",
            "17",
            "17;8;2;1",
            "0;8",
            "17;0",
            "1025;8",
            "17;8;0.5",
            "17;8;5",
            "-17;8",
            "1e3;8",
            "17;8;",
            ";8",
            "17.0.0;8",
            "123456789;8",
            "17;8 ",
            "nan;8",
            "inf;8",
            ".;8",
        ] {
            assert_eq!(report_cell(&st(hostile)), None, "{hostile:?}");
        }
        // Not ended, or ended by something else.
        assert_eq!(report_cell(b"\x1b]1337;ReportCellSize=17;8"), None);
        assert_eq!(report_cell(b"\x1b]1337;ReportCellSize=17;8\x1b["), None);
        assert_eq!(report_cell(b"]1337;ReportCellSize=17;8\x07"), None);
    }

    #[test]
    fn the_feature_query_says_the_placeholder_cells_only_with_u_1_and_ok() {
        // The answer Kitty's documentation gives, with the number asked.
        assert_eq!(
            placeholders(b"\x1b_Gi=32,e=T,U=1;OK\x1b\\\x1b[?62;c"),
            Some(true)
        );
        assert_eq!(placeholders(b"\x1b_Gi=32,e=T,C=1,U=1;OK\x1b\\"), Some(true));
        // The feature query known, the cells not.
        assert_eq!(placeholders(b"\x1b_Gi=32,e=T;OK\x1b\\"), Some(false));
        // The feature query not known: answered as the plain one.
        assert_eq!(placeholders(b"\x1b_Gi=32;OK\x1b\\"), Some(false));
        assert_eq!(
            placeholders(b"\x1b_Gi=32,e=T,U=1;EINVAL:no\x1b\\"),
            Some(false)
        );
        assert_eq!(placeholders(b"\x1b_Gi=32,e=T,U=11;OK\x1b\\"), Some(false));
        for none in [
            &b""[..],
            b"\x1b[?62;c",
            b"\x1b_Gi=31,e=T,U=1;OK\x1b\\",
            b"\x1b_Gi=32,e=T,U=1;OK",
        ] {
            assert_eq!(placeholders(none), None, "{none:?}");
        }
        assert!(PLACEHOLDER_QUERY.ends_with("\x1b[c"));
    }

    #[test]
    fn every_field_is_read_from_one_answer() {
        let caps = capabilities(WINDOWS_TERMINAL);
        assert_eq!(
            caps,
            Capabilities {
                sixel: true,
                cell: Some((10, 20)),
                answered: true,
                ..Capabilities::default()
            }
        );
        let wezterm = b"\x1bP>|WezTerm 20240203-110809-5046fc22\x1b\\\x1b[6;36;16t\x1b]1337;ReportCellSize=18.0;8.0;2.0\x1b\\\x1b[?65;4;6;18;22c";
        let caps = capabilities(wezterm);
        assert!(caps.sixel && caps.answered && !caps.kitty);
        assert_eq!((caps.iterm2, caps.cell), (Some((16, 36)), Some((16, 36))));
        assert_eq!(
            caps.version.as_deref(),
            Some("WezTerm 20240203-110809-5046fc22")
        );
        assert_eq!(capabilities(b""), Capabilities::default());
        assert_eq!(capabilities(&[0xff; 256]), Capabilities::default());
    }

    #[test]
    fn the_general_query_has_no_kitty_sequence_and_ends_with_the_device_attributes() {
        assert_eq!(
            GENERAL_QUERY,
            "\x1b[>0q\x1b[16t\x1b]1337;ReportCellSize\x1b\\\x1b[c"
        );
        assert!(!GENERAL_QUERY.contains("\x1b_"));
        assert!(GENERAL_QUERY.ends_with("\x1b[c") && ITERM_CELL_QUERY.ends_with("\x1b[c"));
    }
}
