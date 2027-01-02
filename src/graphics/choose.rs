//! Which terminal this is and what it is sent: the terminals known to place a
//! picture by cells, the ones that take it compressed, and how the choice is
//! told on the information page.

use super::probe::Capabilities;
use super::{Grid, State, compressing, state};
use crate::config::Pictures;

/// The terminals known to place a picture by placeholder cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terminal {
    Kitty,
    Ghostty,
    /// One the option names (`pictures = "kitty"`): Xylem does not know it.
    Other,
}

impl Terminal {
    pub fn name(self) -> &'static str {
        match self {
            Terminal::Kitty => "Kitty",
            Terminal::Ghostty => "Ghostty",
            Terminal::Other => "Kitty's protocol",
        }
    }
}

/// How pictures go to the terminal as pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// The terminal holds the image; placeholder cells say where it shows.
    Kitty(Terminal),
    /// Painted at the cursor, in 24 bits, as a PNG or JPEG file
    /// (`OSC 1337 ; File`).
    Iterm2,
    /// Painted at the cursor, in 256 colors.
    Sixel,
}

impl Backend {
    /// The pixels are painted over the cells, and Xylem remembers where:
    /// the terminal holds no image to place or to delete.
    pub fn painted(self) -> bool {
        !matches!(self, Backend::Kitty(_))
    }
}

/// How pictures are drawn, for the information page.
pub fn describe(option: Pictures) -> String {
    // What a picture is drawn in when not by the terminal's graphics.
    let blocks = match super::grid() {
        Grid::Half => "half blocks",
        Grid::Sextant => "sextants",
        Grid::Octant => "octants",
    };
    match (option, state()) {
        (Pictures::Blocks, _) => format!("{blocks} (the option says so)"),
        (_, State::Yes(Backend::Kitty(t))) if compressing() => {
            format!("the terminal's graphics ({}, compressed)", t.name())
        }
        (_, State::Yes(Backend::Kitty(t))) => format!("the terminal's graphics ({})", t.name()),
        (_, State::Yes(Backend::Sixel)) => "the terminal's graphics (Sixel, 256 colors)".into(),
        (_, State::Yes(Backend::Iterm2)) => match super::note() {
            Some(note) => format!("the terminal's graphics (iTerm2's protocol; {note})"),
            None => "the terminal's graphics (iTerm2's protocol)".into(),
        },
        (_, State::NoAnswer) => format!("{blocks} (the terminal did not answer for its graphics)"),
        (_, State::NoCell) => format!("{blocks} (the terminal did not say the size of its cells)"),
        (_, State::Flawed) => {
            format!("{blocks} (this terminal's graphics are known to leave marks)")
        }
        (_, State::NotKnown | State::Unknown) => {
            format!("{blocks} (no graphics known in this terminal)")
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

/// The pictures may go compressed to the terminal that answered `version`,
/// by that answer alone, never by `TERM` (a Ghostty may keep the
/// `xterm-kitty` of an old setup). Kitty (`kitty(0.35.2)`) has taken them
/// so since the protocol began. Ghostty only from 1.4.0: a valid zlib stream
/// brought down 1.3.0-dev on 2026-12-06, and its pull request 14422 fixed
/// that in 1.4.0. The version as semantic versioning: `1.4.0-dev` comes
/// before `1.4.0` (it may be older than the fix), `1.4.1-dev` after; the
/// `+build` is left out. Anything else, or no version: not compressed.
pub(super) fn compresses(version: Option<&str>) -> bool {
    version.is_some_and(|v| v.starts_with("kitty(") || ghostty_fixed(v))
}

pub(super) fn ghostty_fixed(version: &str) -> bool {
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

/// Nothing is asked in here: the terminal inside Xylem draws no graphics, and
/// tmux, screen and Zellij say they do whatever the terminal outside them
/// does.
pub fn inside_another(env: impl Fn(&str) -> Option<String>) -> bool {
    let term = env("TERM").unwrap_or_default();
    env("XY_TERMINAL").is_some()
        || env("TMUX").is_some()
        || env("ZELLIJ").is_some()
        || term.starts_with("screen")
        || term.starts_with("tmux")
}

/// What is known to go wrong in a terminal, by the start of its name in the
/// answer to `XTVERSION`. It only takes a protocol away, never gives one the
/// terminal did not say it has: a name may be forged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Flaws {
    pub no_sixel: bool,
    pub no_iterm2: bool,
    /// Said on the information page.
    pub note: Option<&'static str>,
}

/// The flaws of the terminal that answered `version`.
///
/// - Konsole erases the images beside the one written and one column more
///   (KDE bugs 529857 and 529742, seen by ratatui-image and yazi, 2026).
/// - Warp does not erase the pixels of iTerm2's protocol when text is written
///   over them (ratatui-image, 2026).
/// - Contour does not erase its Sixel pixels either (ratatui-image, 2026).
/// - iTerm2 before 3.7.8 keeps the memory of every image drawn over another
///   (its release notes of 3.7.8).
pub(super) fn flaws(version: Option<&str>) -> Flaws {
    let Some(v) = version else {
        return Flaws::default();
    };
    if v.starts_with("Konsole ") {
        return Flaws {
            no_sixel: true,
            no_iterm2: true,
            note: None,
        };
    }
    if v.starts_with("Warp") {
        return Flaws {
            no_iterm2: true,
            ..Flaws::default()
        };
    }
    if v.starts_with("contour ") {
        return Flaws {
            no_sixel: true,
            ..Flaws::default()
        };
    }
    if let Some(rest) = v.strip_prefix("iTerm2 ")
        && older(rest, (3, 7, 8))
    {
        return Flaws {
            note: Some("before 3.7.8 it keeps the memory of every page shown"),
            ..Flaws::default()
        };
    }
    Flaws::default()
}

/// `version` (`3.7.11`, `3.6.0beta1`) comes before `than`; false when it is
/// not three numbers.
fn older(version: &str, than: (u32, u32, u32)) -> bool {
    let mut numbers = version.split('.').map(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        (!digits.is_empty() && digits.len() <= 6)
            .then(|| digits.parse::<u32>().ok())
            .flatten()
    });
    match (numbers.next(), numbers.next(), numbers.next()) {
        (Some(Some(a)), Some(Some(b)), Some(Some(c))) => (a, b, c) < than,
        _ => false,
    }
}

/// The size of a cell for iTerm2's protocol, of the two a terminal gave:
/// `reported` is points times a scale written with few digits (WezTerm says
/// `16.5;7.5;1.3` for cells of 10 by 22, which gives 9 by 21), `answered` is
/// whole pixels (`CSI 16 t`). When they are a pixel apart at most it is the
/// same size and the whole pixels are right. Further apart, `CSI 16 t` was
/// given in points (iTerm2 on a Retina screen) and the reported one is right.
pub(super) fn iterm_cell(reported: (u16, u16), answered: Option<(u16, u16)>) -> (u16, u16) {
    match answered {
        Some(cell) if cell.0.abs_diff(reported.0) <= 1 && cell.1.abs_diff(reported.1) <= 1 => cell,
        _ => reported,
    }
}

/// What the terminal that said `caps` draws pictures with, and the size of
/// its cells for that: iTerm2's protocol (24 bits) before Sixel (256 colors).
/// Else why not, as a [`State`].
pub(super) fn choose(caps: &Capabilities) -> Result<(Backend, (u16, u16)), State> {
    if !caps.answered {
        return Err(State::NoAnswer);
    }
    let flaws = flaws(caps.version.as_deref());
    let iterm2 = caps.iterm2.filter(|_| !flaws.no_iterm2);
    if let Some(cell) = iterm2 {
        return Ok((Backend::Iterm2, iterm_cell(cell, caps.cell)));
    }
    if caps.sixel && !flaws.no_sixel {
        return match caps.cell {
            Some(cell) => Ok((Backend::Sixel, cell)),
            None => Err(State::NoCell),
        };
    }
    let flawed = (caps.iterm2.is_some() && flaws.no_iterm2) || (caps.sixel && flaws.no_sixel);
    Err(if flawed {
        State::Flawed
    } else {
        State::NotKnown
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(
        sixel: bool,
        iterm2: Option<(u16, u16)>,
        cell: Option<(u16, u16)>,
        v: Option<&str>,
    ) -> Capabilities {
        Capabilities {
            kitty: false,
            sixel,
            iterm2,
            cell,
            version: v.map(str::to_string),
            answered: true,
        }
    }

    #[test]
    fn iterm2_comes_before_sixel_and_sixel_needs_the_size_of_a_cell() {
        // Windows Terminal: Sixel, cells of 10 by 20, no name.
        assert_eq!(
            choose(&caps(true, None, Some((10, 20)), None)),
            Ok((Backend::Sixel, (10, 20)))
        );
        // WezTerm has both: the one with 24 bits.
        assert_eq!(
            choose(&caps(
                true,
                Some((16, 36)),
                Some((8, 18)),
                Some("WezTerm 20240203")
            )),
            Ok((Backend::Iterm2, (16, 36)))
        );
        // WezTerm on Linux at 1.3: its scale is rounded, `CSI 16 t` is not.
        assert_eq!(
            choose(&caps(
                true,
                Some((9, 21)),
                Some((10, 22)),
                Some("WezTerm 20240203-110809-5046fc22")
            )),
            Ok((Backend::Iterm2, (10, 22)))
        );
        assert_eq!(iterm_cell((9, 21), None), (9, 21));
        assert_eq!(iterm_cell((8, 17), Some((8, 17))), (8, 17));
        assert_eq!(iterm_cell((9, 21), Some((11, 22))), (9, 21));
        assert_eq!(choose(&caps(true, None, None, None)), Err(State::NoCell));
        assert_eq!(
            choose(&caps(false, None, Some((10, 20)), None)),
            Err(State::NotKnown)
        );
        // It never answered the device attributes.
        let silent = Capabilities {
            sixel: true,
            cell: Some((10, 20)),
            ..Capabilities::default()
        };
        assert_eq!(choose(&silent), Err(State::NoAnswer));
    }

    #[test]
    fn a_flaw_takes_a_protocol_away_and_never_gives_one() {
        let konsole = Some("Konsole 25.12.0");
        assert_eq!(
            choose(&caps(true, Some((9, 18)), Some((9, 18)), konsole)),
            Err(State::Flawed)
        );
        // A forged name turns the graphics off, no more.
        assert_eq!(
            choose(&caps(false, None, Some((9, 18)), konsole)),
            Err(State::NotKnown)
        );
        // Warp: no iTerm2 protocol; with Sixel said, Sixel.
        assert_eq!(
            choose(&caps(
                false,
                Some((9, 18)),
                Some((9, 18)),
                Some("Warp v0.2026")
            )),
            Err(State::Flawed)
        );
        assert_eq!(
            choose(&caps(true, None, Some((9, 18)), Some("contour 0.9"))),
            Err(State::Flawed)
        );
        assert_eq!(flaws(Some("foot(1.20.1)")), Flaws::default());
        assert_eq!(flaws(None), Flaws::default());
    }

    #[test]
    fn an_old_iterm2_is_used_and_said() {
        assert!(flaws(Some("iTerm2 3.7.7")).note.is_some());
        assert!(flaws(Some("iTerm2 3.5.5beta1")).note.is_some());
        for new in [
            "iTerm2 3.7.8",
            "iTerm2 3.7.11",
            "iTerm2 4.0.0",
            "iTerm2 abc",
            "iTerm2 3.7",
        ] {
            assert_eq!(flaws(Some(new)), Flaws::default(), "{new}");
        }
        assert_eq!(
            choose(&caps(
                true,
                Some((16, 34)),
                Some((8, 17)),
                Some("iTerm2 3.7.7")
            ))
            .map(|c| c.0),
            Ok(Backend::Iterm2)
        );
    }

    #[test]
    fn nothing_is_asked_inside_another_terminal() {
        let env = |vars: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                vars.iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert!(!inside_another(env(&[("TERM", "xterm-256color")])));
        assert!(!inside_another(env(&[])));
        for vars in [
            &[("XY_TERMINAL", "1")][..],
            &[("TMUX", "/tmp/tmux-1000/default,1,0")],
            &[("ZELLIJ", "0")],
            &[("TERM", "screen-256color")],
            &[("TERM", "tmux-256color")],
        ] {
            assert!(inside_another(env(vars)), "{vars:?}");
        }
    }
}
