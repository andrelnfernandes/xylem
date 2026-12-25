//! Logs (docs/plans/viewer-logs.md): how one is told, the level of each line
//! and its color, and the ANSI sequences a program wrote into it, of which only
//! the text color is kept.
//!
//! Nothing here adds to what reaches the terminal: the ANSI parser only takes
//! sequences out, and the only thing it gives back is a color.

use std::path::Path;
use std::sync::Arc;

use super::lines::LineSource;
use crate::highlight::{self, Highlighter, LineColors};

/// Lines looked at to tell a log by its contents.
const SNIFF_LINES: usize = 200;
/// Columns of a line where its level is looked for.
const LEVEL_COLUMNS: usize = 120;
/// Lines with no level of their own (a stack trace) that take the one before.
const INHERIT: usize = 200;
/// Characters of a line given a color: past them the line has the text color.
const COLORED_CHARS: usize = 10_000;

/// A log by its name: `.log`, `.out`, `.err`, a rotated one (`app.log.1`,
/// `app.log.2026-11-16`, `app.log.1.gz`), or the system's own.
pub fn is_log_name(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let name = name.to_ascii_lowercase();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    matches!(ext.as_deref(), Some("log" | "out" | "err"))
        || name.contains(".log.")
        || name.ends_with(".journal.txt")
        || matches!(
            name.as_str(),
            "syslog" | "messages" | "kern.log" | "auth.log" | "daemon.log" | "dmesg"
        )
        || name.starts_with("syslog.")
        || name.starts_with("messages.")
}

/// A log by its contents: most of its first lines start with a date and time.
pub fn looks_like_log(lines: &(impl LineSource + ?Sized)) -> bool {
    let n = lines.count().min(SNIFF_LINES);
    let mut seen = 0;
    let mut dated = 0;
    for i in 0..n {
        let line = lines.line(i);
        if line.trim().is_empty() {
            continue;
        }
        seen += 1;
        if starts_with_time(line) {
            dated += 1;
        }
    }
    seen >= 3 && dated * 2 > seen
}

/// `2026-11-16 10:00`, `2026-11-16T10:00`, `[2026-11-16 ...`, or syslog's
/// `Nov 16 10:00:00`.
fn starts_with_time(line: &str) -> bool {
    let b = line.trim_start_matches('[').as_bytes();
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let iso = (0..4).all(digit)
        && b.get(4) == Some(&b'-')
        && digit(5)
        && digit(6)
        && b.get(7) == Some(&b'-')
        && digit(8)
        && digit(9)
        && matches!(b.get(10), Some(b' ' | b'T'))
        && digit(11)
        && digit(12)
        && b.get(13) == Some(&b':');
    const MONTHS: [&[u8]; 12] = [
        b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov",
        b"Dec",
    ];
    let syslog = b.len() >= 15
        && MONTHS.contains(&&b[..3])
        && b[3] == b' '
        && (b[4] == b' ' || b[4].is_ascii_digit())
        && b[5].is_ascii_digit()
        && b[6] == b' '
        && digit(7)
        && digit(8)
        && b[9] == b':';
    iso || syslog
}

/// How serious a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    Debug = 1,
    Info = 2,
    Warn = 3,
    Error = 4,
}

impl Level {
    fn from_byte(b: u8) -> Option<Level> {
        match b {
            1 => Some(Level::Debug),
            2 => Some(Level::Info),
            3 => Some(Level::Warn),
            4 => Some(Level::Error),
            _ => None,
        }
    }
}

/// The level a line says it has: the first level word in its first columns,
/// as a whole word in any case, or syslog's `<n>` at its start.
pub fn level_of(line: &str) -> Option<Level> {
    if let Some(rest) = line.strip_prefix('<')
        && let Some((n, _)) = rest.split_once('>')
        && (1..=3).contains(&n.len())
        && let Ok(n) = n.parse::<u16>()
    {
        return Some(match n % 8 {
            0..=3 => Level::Error,
            4 => Level::Warn,
            5 | 6 => Level::Info,
            _ => Level::Debug,
        });
    }
    let head: String = line.chars().take(LEVEL_COLUMNS).collect();
    head.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| (3..=8).contains(&w.len()))
        .find_map(|w| match w.to_ascii_uppercase().as_str() {
            "FATAL" | "CRIT" | "CRITICAL" | "PANIC" | "ERROR" | "ERR" | "EMERG" | "ALERT"
            | "SEVERE" => Some(Level::Error),
            "WARN" | "WARNING" => Some(Level::Warn),
            "INFO" | "NOTICE" => Some(Level::Info),
            "DEBUG" | "TRACE" => Some(Level::Debug),
            _ => None,
        })
}

/// The level of each line of a text read whole: a line with none of its own
/// takes the one before, for at most [`INHERIT`] lines. One byte per line.
pub fn levels(lines: &(impl LineSource + ?Sized)) -> Vec<u8> {
    let mut out = Vec::with_capacity(lines.count());
    let mut last: Option<(Level, usize)> = None;
    for i in 0..lines.count() {
        let own = level_of(lines.line(i));
        let level = match own {
            Some(l) => {
                last = Some((l, i));
                Some(l)
            }
            None => last.filter(|&(_, at)| i - at <= INHERIT).map(|(l, _)| l),
        };
        out.push(level.map_or(0, |l| l as u8));
    }
    out
}

/// The text color of each piece of a line, from its ANSI colors (`None`: the
/// text's own color).
pub type AnsiLine = Vec<(Option<(u8, u8, u8)>, String)>;

/// A text without its ANSI sequences.
pub struct Stripped {
    pub text: String,
    /// The colors of each line, when any of them had one.
    pub colors: Option<Vec<AnsiLine>>,
    /// Sequences taken out that were not a text color.
    pub removed: usize,
}

/// The text has an escape sequence (7 or 8 bits) to take out.
pub fn has_escapes(text: &str) -> bool {
    text.contains([
        '\u{1b}', '\u{9b}', '\u{9d}', '\u{90}', '\u{98}', '\u{9e}', '\u{9f}',
    ])
}

/// The text has what a terminal or a printer would not show as it is: an
/// escape sequence, or a backspace (the bold and the underline of a manual
/// page, each letter struck twice).
pub fn has_terminal_codes(text: &str) -> bool {
    has_escapes(text) || text.contains('\u{8}')
}

/// The color of bold text that has no color of its own, and of underlined
/// text: the viewer's lines carry a color and nothing else, so the two are
/// told apart by one, as the pager `most` does.
const BOLD: (u8, u8, u8) = (114, 159, 207);
const UNDERLINE: (u8, u8, u8) = (138, 226, 52);

/// Takes the ANSI sequences out of `text`: the text color of SGR (`ESC [ ...
/// m`) is kept; every other sequence (cursor, OSC 52 and its clipboard, OSC 8
/// links, DCS, APC...) is dropped and counted. Tabs are expanded here, so the
/// colors stay on their characters. Other control characters are left for the
/// viewer to show as `·`.
pub fn strip_ansi(text: &str) -> Stripped {
    // The 8-bit forms (C1) as their 7-bit ones, so the parser sees them.
    let mut seven = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{9b}' | '\u{9d}' | '\u{90}' | '\u{98}' | '\u{9e}' | '\u{9f}' | '\u{9c}' => {
                seven.push('\u{1b}');
                seven.push(char::from_u32(c as u32 - 0x40).unwrap_or('['));
            }
            _ => seven.push(c),
        }
    }
    let mut p = Performer {
        text: String::with_capacity(seven.len()),
        line: Vec::new(),
        lines: Vec::new(),
        fg: None,
        bold: false,
        underline: false,
        over: None,
        col: 0,
        removed: 0,
        colored: false,
    };
    let mut parser = vte::Parser::new();
    parser.advance(&mut p, seven.as_bytes());
    if !p.line.is_empty() || !p.text.ends_with('\n') {
        p.end_line();
    }
    Stripped {
        colors: p.colored.then_some(p.lines),
        text: p.text,
        removed: p.removed,
    }
}

/// The most of a text [`lines_that_fit`] looks at: no screen holds more.
pub const FIT_MAX: usize = 1 << 20;

/// `xy -F --view`: the lines of `data` as the viewer would show them, when
/// it is a text that fits `rows` rows of `cols` columns; `None` when it does
/// not, or is not plainly a text (not UTF-8, or with a NUL), which is for the
/// viewer to open.
///
/// What comes back is what reaches the terminal, so it goes through what the
/// viewer's lines go through: the escape sequences taken out and only the
/// text colors kept ([`strip_ansi`]), the tabs expanded, and every control
/// character and bidi control as `·`. With `squeeze`, a blank line after a
/// blank line is left out. A line wider than the screen counts the rows it
/// wraps into.
pub fn lines_that_fit(
    data: &[u8],
    squeeze: bool,
    cols: usize,
    rows: usize,
) -> Option<Vec<AnsiLine>> {
    if data.len() > FIT_MAX || data.contains(&0) || cols == 0 {
        return None;
    }
    let text = std::str::from_utf8(data).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.is_empty() {
        return Some(Vec::new());
    }
    let stripped = strip_ansi(text);
    let lines = stripped.colors.unwrap_or_else(|| {
        let body = stripped.text.strip_suffix('\n').unwrap_or(&stripped.text);
        body.split('\n')
            .map(|line| vec![(None, line.to_string())])
            .collect()
    });
    let mut fit = Vec::new();
    let (mut used, mut blank_before) = (0, false);
    for line in lines {
        let line: AnsiLine = line
            .into_iter()
            .map(|(color, piece)| {
                let shown = piece
                    .trim_end_matches('\r')
                    .chars()
                    .map(|c| match c.is_control() || crate::bidi::is_bidi(c) {
                        true => '·',
                        false => c,
                    })
                    .collect();
                (color, shown)
            })
            .collect();
        let blank = line.iter().all(|(_, piece)| piece.trim().is_empty());
        if squeeze && blank && blank_before {
            continue;
        }
        blank_before = blank;
        let width: usize = line
            .iter()
            .map(|(_, piece)| ratatui::text::Span::raw(piece.as_str()).width())
            .sum();
        used += width.div_ceil(cols).max(1);
        if used > rows {
            return None;
        }
        fit.push(line);
    }
    Some(fit)
}

struct Performer {
    text: String,
    line: AnsiLine,
    lines: Vec<AnsiLine>,
    fg: Option<(u8, u8, u8)>,
    /// SGR 1 and SGR 4, which show as a color where the text has none.
    bold: bool,
    underline: bool,
    /// The character a backspace took back, for the next one to strike over.
    over: Option<char>,
    col: usize,
    removed: usize,
    colored: bool,
}

impl Performer {
    /// The color of what is written now: its own, or that of its weight.
    fn color(&self) -> Option<(u8, u8, u8)> {
        self.fg.or(if self.underline {
            Some(UNDERLINE)
        } else if self.bold {
            Some(BOLD)
        } else {
            None
        })
    }

    fn put(&mut self, s: &str) {
        self.put_in(self.color(), s);
    }

    fn put_in(&mut self, color: Option<(u8, u8, u8)>, s: &str) {
        self.colored |= color.is_some();
        self.text.push_str(s);
        self.col += s.chars().count();
        match self.line.last_mut() {
            Some((c, piece)) if *c == color => piece.push_str(s),
            _ => self.line.push((color, s.to_string())),
        }
    }

    /// A backspace: the last character of the line is taken back, and the
    /// next one says what the two make. At the start of a line it is nothing.
    fn back(&mut self) {
        let Some((_, piece)) = self.line.last_mut() else {
            return;
        };
        let Some(c) = piece.pop() else { return };
        if piece.is_empty() {
            self.line.pop();
        }
        self.text.pop();
        self.col = self.col.saturating_sub(1);
        self.over = Some(c);
    }

    fn end_line(&mut self) {
        self.over = None;
        self.lines.push(std::mem::take(&mut self.line));
        self.col = 0;
    }

    /// SGR 1, 4, 22, 24 and 0, among the colors `highlight::sgr` reads.
    fn weights(&mut self, params: &vte::Params) {
        let params: Vec<&[u16]> = params.iter().collect();
        let mut i = 0;
        while let Some(param) = params.get(i) {
            i += 1;
            match param {
                [0] => (self.bold, self.underline) = (false, false),
                [1] => self.bold = true,
                [22] => self.bold = false,
                [24] | [4, 0] => self.underline = false,
                [4] | [4, _] => self.underline = true,
                // A color by number (`38;5;n`) or by RGB (`38;2;r;g;b`):
                // its arguments are not weights.
                [38 | 48] => {
                    i += match params.get(i) {
                        Some([5]) => 2,
                        Some([2]) => 4,
                        _ => 0,
                    }
                }
                _ => {}
            }
        }
    }
}

impl vte::Perform for Performer {
    fn print(&mut self, c: char) {
        let mut buf = [0u8; 4];
        // Struck over what a backspace took back: the same letter twice is
        // bold, a letter and `_` is that letter underlined; anything else is
        // the second one alone, as a screen would show.
        let (c, color) = match self.over.take() {
            Some('_') => (c, Some(UNDERLINE)),
            Some(under) if c == '_' => (under, Some(UNDERLINE)),
            Some(under) if under == c => (c, Some(BOLD)),
            _ => (c, None),
        };
        match color {
            Some(color) => self.put_in(self.fg.or(Some(color)), c.encode_utf8(&mut buf)),
            None => self.put(c.encode_utf8(&mut buf)),
        }
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            b'\n' => {
                self.text.push('\n');
                self.end_line();
            }
            8 => self.back(),
            b'\t' => {
                let n = 8 - self.col % 8;
                self.put(&" ".repeat(n));
            }
            // Shown as `·` by the viewer, as in any text.
            b => {
                let c = char::from(b);
                let mut buf = [0u8; 4];
                self.put(c.encode_utf8(&mut buf));
            }
        }
    }

    fn csi_dispatch(&mut self, params: &vte::Params, inter: &[u8], ignore: bool, action: char) {
        if action == 'm' && inter.is_empty() && !ignore {
            let text: Vec<String> = params
                .iter()
                .map(|sub| sub.iter().map(u16::to_string).collect::<Vec<_>>().join(":"))
                .collect();
            self.fg = highlight::sgr(&text.join(";"), self.fg);
            self.weights(params);
        } else {
            self.removed += 1;
        }
    }

    fn osc_dispatch(&mut self, _: &[&[u8]], _: bool) {
        self.removed += 1;
    }

    fn hook(&mut self, _: &vte::Params, _: &[u8], _: bool, _: char) {
        self.removed += 1;
    }

    fn esc_dispatch(&mut self, _: &[u8], _: bool, _: u8) {
        self.removed += 1;
    }
}

/// The colors of a log: by the level of each line, and by the ANSI colors of
/// a text read whole, which win where a line has them.
pub fn colors(
    levels: Option<Arc<Vec<u8>>>,
    ansi: Option<Arc<Vec<AnsiLine>>>,
) -> Option<Highlighter> {
    let palette = [
        highlight::tone((136, 138, 133)), // debug
        crate::config::theme().text,      // info
        highlight::tone((237, 212, 0)),   // warning
        highlight::tone((239, 41, 41)),   // error
    ];
    let text = crate::config::theme().text;
    let colors: LineColors = Box::new(move |i, line: &str| {
        if let Some(ansi) = ansi.as_ref().and_then(|a| a.get(i))
            && ansi.iter().any(|(c, _)| c.is_some())
        {
            return ansi
                .iter()
                .map(|(c, s)| (c.map_or(text, highlight::tone), s.clone()))
                .collect();
        }
        let level = match &levels {
            Some(l) => l.get(i).copied().and_then(Level::from_byte),
            None => level_of(line),
        };
        match level {
            Some(l) => vec![(
                palette[l as usize - 1],
                line.chars().take(COLORED_CHARS).collect(),
            )],
            None => Vec::new(),
        }
    });
    Highlighter::per_line("Log", colors)
}

/// The colors of what a program wrote for a terminal and is not a log: the
/// ANSI colors alone, with no level read into its lines.
pub fn terminal_colors(ansi: Option<Arc<Vec<AnsiLine>>>) -> Option<Highlighter> {
    let ansi = ansi?;
    let text = crate::config::theme().text;
    let colors: LineColors = Box::new(move |i, _: &str| {
        ansi.get(i).map_or_else(Vec::new, |line| {
            line.iter()
                .map(|(c, s)| (c.map_or(text, highlight::tone), s.clone()))
                .collect()
        })
    });
    Highlighter::per_line("Terminal", colors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backspace_strikes_over_as_a_manual_page_does() {
        // Bold: each letter twice. Underline: `_` and the letter.
        let s = strip_ansi("N\x08NA\x08A _\x08f_\x08i plain\n\x08x a\x08b\n");
        assert_eq!(s.text, "NA fi plain\nx b\n");
        let colors = s.colors.unwrap();
        assert_eq!(colors[0][0], (Some(BOLD), "NA".to_string()));
        assert_eq!(colors[0][2], (Some(UNDERLINE), "fi".to_string()));
        assert_eq!(colors[0][3], (None, " plain".to_string()));
        assert!(colors[1].iter().all(|(c, _)| c.is_none()));
        assert!(!has_terminal_codes(&s.text));
    }

    #[test]
    fn bold_and_underline_of_sgr_show_as_colors() {
        let s = strip_ansi("\x1b[1mNAME\x1b[0m \x1b[4mfile\x1b[24m \x1b[1;31mred\x1b[m\n");
        assert_eq!(s.text, "NAME file red\n");
        let line = &s.colors.unwrap()[0];
        assert_eq!(line[0], (Some(BOLD), "NAME".to_string()));
        assert_eq!(line[2], (Some(UNDERLINE), "file".to_string()));
        assert!(line[4].0.is_some_and(|c| c != BOLD), "its own color wins");
        // The arguments of a color by number are not weights.
        let s = strip_ansi("\x1b[38;5;1mx\x1b[39my\n");
        assert_eq!(s.colors.unwrap()[0][1], (None, "y".to_string()));
    }

    #[test]
    fn logs_by_name() {
        for name in [
            "a.log",
            "x/app.LOG",
            "app.log.1",
            "app.log.2026-11-16",
            "app.log.3.gz",
            "syslog",
            "messages.1",
            "run.out",
            "run.err",
            "boot.journal.txt",
        ] {
            assert!(is_log_name(Path::new(name)), "{name}");
        }
        for name in ["log", "a.txt", "catalog.rs", "blog.md"] {
            assert!(!is_log_name(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn logs_by_contents() {
        let log: Vec<String> = [
            "2026-11-16 10:00:01 INFO start",
            "2026-11-16T10:00:02Z WARN slow",
            "  at frame 1",
            "[2026-11-16 10:00:03] ERROR bad",
        ]
        .map(String::from)
        .to_vec();
        assert!(looks_like_log(log.as_slice()));
        let syslog: Vec<String> = [
            "Nov 16 10:00:00 host a",
            "Nov  6 10:00:01 host b",
            "Nov 16 10:00:02 host c",
        ]
        .map(String::from)
        .to_vec();
        assert!(looks_like_log(syslog.as_slice()));
        let code: Vec<String> = ["fn main() {", "    let x = 2026;", "}"]
            .map(String::from)
            .to_vec();
        assert!(!looks_like_log(code.as_slice()));
    }

    #[test]
    fn levels_by_word_syslog_and_json() {
        assert_eq!(level_of("2026-11-16 ERROR: disk"), Some(Level::Error));
        assert_eq!(level_of("[warning] slow"), Some(Level::Warn));
        assert_eq!(level_of("INFO no error here"), Some(Level::Info));
        assert_eq!(
            level_of(r#"{"level":"debug","msg":"x"}"#),
            Some(Level::Debug)
        );
        assert_eq!(level_of("<3>kernel: oops"), Some(Level::Error));
        assert_eq!(level_of("<14>user: hi"), Some(Level::Info));
        assert_eq!(level_of("terrors and informed"), None, "whole words only");
        let far = format!("{}ERROR", "x".repeat(200));
        assert_eq!(level_of(&far), None, "only the first columns");
        let lines: Vec<String> = ["ERROR a", "  at b", "INFO c", "d"]
            .map(String::from)
            .to_vec();
        assert_eq!(levels(lines.as_slice()), [4, 4, 2, 2]);
    }

    #[test]
    fn a_text_that_fits_the_screen_comes_as_its_lines_and_no_other_does() {
        let plain = |line: &str| vec![(None, line.to_string())];
        let fit = |data: &[u8]| lines_that_fit(data, false, 20, 3);
        assert_eq!(fit(b"one\ntwo\n"), Some(vec![plain("one"), plain("two")]));
        assert_eq!(fit(b"one\r\ntwo"), Some(vec![plain("one"), plain("two")]));
        assert_eq!(fit(b""), Some(vec![]));
        // Three rows hold three lines, not four, and a wide line wraps.
        assert!(fit(b"1\n2\n3\n").is_some());
        assert_eq!(fit(b"1\n2\n3\n4\n"), None);
        assert!(fit(&[b'x'; 60]).is_some());
        assert_eq!(fit(&[b'x'; 61]), None);
        // Not plainly a text: for the viewer.
        assert_eq!(fit(b"\xff\xfe"), None);
        assert_eq!(fit(b"a\0b"), None);
        assert_eq!(lines_that_fit(&vec![b'\n'; FIT_MAX + 1], true, 20, 3), None);
        // Blank lines in a row are one with -s.
        assert_eq!(fit(b"a\n\n\n\n\nb\n"), None);
        assert_eq!(
            lines_that_fit(b"a\n\n \n\n\nb\n", true, 20, 3),
            Some(vec![plain("a"), plain(""), plain("b")])
        );
    }

    #[test]
    fn what_fits_reaches_the_terminal_with_its_colors_and_nothing_else() {
        // A color is kept as a color; the title of the window (OSC 0), the
        // clipboard (OSC 52) and a cursor move are gone; a control and a
        // bidi control show as a dot.
        let data = "\u{1b}[31mred\u{1b}[m \u{1b}]0;title\u{7}\u{1b}]52;c;aGk=\u{7}\u{1b}[2Jx\u{7}\u{202e}y\n";
        let lines = lines_that_fit(data.as_bytes(), false, 80, 24).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0][0], (Some((204, 0, 0)), "red".to_string()));
        let text: String = lines[0].iter().map(|(_, piece)| piece.as_str()).collect();
        assert!(text.starts_with("red "), "{text:?}");
        assert!(text.ends_with("x··y"), "{text:?}");
        assert!(!text.contains(['\u{1b}', '\u{7}', '\u{202e}']), "{text:?}");
        // A tab is spaces, so its width is counted.
        let tabbed = lines_that_fit(b"a\tb\n", false, 80, 24).unwrap();
        assert!(!tabbed[0][0].1.contains('\t'), "{tabbed:?}");
    }

    #[test]
    fn ansi_keeps_the_color_and_drops_the_rest() {
        let s = strip_ansi(
            "\x1b[31mred\x1b[0m plain\n\x1b]52;c;ZXZpbA==\x07x\x1b[2Jy\n\u{9b}32mgreen\n",
        );
        assert_eq!(s.text, "red plain\nxy\ngreen\n");
        assert_eq!(s.removed, 2, "the OSC 52 and the clear screen");
        let colors = s.colors.unwrap();
        assert_eq!(colors.len(), 3);
        assert!(colors[0][0].0.is_some());
        assert_eq!(colors[0][1], (None, " plain".to_string()));
        assert!(colors[2][0].0.is_some(), "the 8-bit CSI too");
        // A tab is expanded, so the colors stay on their characters.
        let s = strip_ansi("a\tb\n");
        assert_eq!(s.text, "a       b\n");
        assert!(s.colors.is_none());
        // DCS and APC, and a sequence left open at the end.
        let s = strip_ansi("a\x1bPq#0\x1b\\b\x1b_hidden\x1b\\c\x1b[");
        assert_eq!(s.text, "abc");
    }

    proptest::proptest! {
        #[test]
        fn no_escape_survives(text in "[a-z \t\n\u{1b}\u{9b}\u{9d}\u{90}\u{9c}\u{7}\\[\\];0-9m]{0,300}") {
            let s = strip_ansi(&text);
            let clean = !has_escapes(&s.text);
            proptest::prop_assert!(clean);
            let lines: Vec<String> = s.text.lines().map(String::from).collect();
            let _ = levels(lines.as_slice());
        }
    }
}
