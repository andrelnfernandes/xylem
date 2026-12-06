//! The graphics of the terminal, for the pictures of the viewer
//! (docs/plans/viewer-images-kitty.md): whether this terminal draws an image
//! sent by the Kitty graphics protocol and placed by placeholder cells.
//!
//! Two things must hold together. The terminal is one known to understand the
//! placeholder cells, by its `TERM`: the query of the protocol does not tell
//! that, and a terminal with the protocol and without them would show a grid
//! of strange characters. And it answers the query. What it answers is input
//! from outside: read within a time and a size, and only compared with the
//! answer expected.

use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use crate::config::Pictures;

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

static STATE: AtomicU8 = AtomicU8::new(0);

fn store(state: State) {
    let n = match state {
        State::Unknown => 0,
        State::NotKnown => 1,
        State::NoAnswer => 2,
        State::Yes(Terminal::Kitty) => 3,
        State::Yes(Terminal::Ghostty) => 4,
    };
    STATE.store(n, Ordering::Relaxed);
}

pub fn state() -> State {
    match STATE.load(Ordering::Relaxed) {
        1 => State::NotKnown,
        2 => State::NoAnswer,
        3 => State::Yes(Terminal::Kitty),
        4 => State::Yes(Terminal::Ghostty),
        _ => State::Unknown,
    }
}

/// How pictures are drawn, for the information page.
pub fn describe(option: Pictures) -> String {
    match (option, state()) {
        (Pictures::Blocks, _) => "half blocks (the option says so)".into(),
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
pub fn known_terminal(env: impl Fn(&str) -> Option<String>) -> Option<Terminal> {
    if env("XY_TERMINAL").is_some() || env("TMUX").is_some() {
        return None;
    }
    match env("TERM")?.as_str() {
        "xterm-kitty" => Some(Terminal::Kitty),
        "xterm-ghostty" => Some(Terminal::Ghostty),
        _ => None,
    }
}

/// The number the query carries, and its answer must bring back.
const QUERY_ID: u32 = 31;

/// The most that is read of an answer, and the longest it is waited for.
#[cfg_attr(not(unix), allow(dead_code))]
const MAX_ANSWER: usize = 256;
#[cfg_attr(not(unix), allow(dead_code))]
const WAIT: Duration = Duration::from_millis(200);

/// The query of the protocol (an image of one pixel, sent only to be
/// answered), then the request for the device attributes, which every
/// terminal answers: that answer ends the wait.
#[cfg_attr(not(unix), allow(dead_code))]
fn query() -> String {
    format!("\x1b_Gi={QUERY_ID},s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c")
}

/// The answer says the terminal has the protocol: the exact sequence, with
/// the number sent.
#[cfg_attr(not(unix), allow(dead_code))]
fn says_ok(answer: &[u8]) -> bool {
    let ok = format!("\x1b_Gi={QUERY_ID};OK\x1b\\");
    answer.windows(ok.len()).any(|w| w == ok.as_bytes())
}

/// The answer to the device attributes is in: `ESC [ ?`, digits and `;`,
/// then `c`.
#[cfg_attr(not(unix), allow(dead_code))]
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
    if option != Pictures::Auto || state() != State::Unknown {
        return;
    }
    let Some(terminal) = known_terminal(|name| std::env::var(name).ok()) else {
        store(State::NotKnown);
        return;
    };
    store(if ask() {
        State::Yes(terminal)
    } else {
        State::NoAnswer
    });
}

/// Pictures go to the terminal as graphics. The viewer asks this once it
/// draws them so (the next stage of the plan).
#[cfg_attr(not(test), allow(dead_code))]
pub fn on(option: Pictures) -> bool {
    option == Pictures::Auto && matches!(state(), State::Yes(_))
}

#[cfg(unix)]
fn ask() -> bool {
    use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
    use std::io::{IsTerminal, Write};
    use std::os::fd::AsFd;
    use std::time::Instant;

    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    if !stdin.is_terminal() || !stdout.is_terminal() {
        return false;
    }
    if stdout.write_all(query().as_bytes()).is_err() || stdout.flush().is_err() {
        return false;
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
    says_ok(&answer)
}

#[cfg(not(unix))]
fn ask() -> bool {
    false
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
    fn the_query_is_one_pixel_and_then_the_device_attributes() {
        assert_eq!(query(), "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c");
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
        // The state is one for the whole program: this test alone sets it.
        store(State::Unknown);
        assert!(!on(Pictures::Auto));
        assert_eq!(
            describe(Pictures::Auto),
            "half blocks (no graphics known in this terminal)"
        );
        store(State::NoAnswer);
        assert!(!on(Pictures::Auto));
        assert_eq!(
            describe(Pictures::Auto),
            "half blocks (the terminal did not answer for its graphics)"
        );
        store(State::Yes(Terminal::Ghostty));
        assert_eq!(state(), State::Yes(Terminal::Ghostty));
        assert!(on(Pictures::Auto) && !on(Pictures::Blocks));
        assert_eq!(
            describe(Pictures::Auto),
            "the terminal's graphics (Ghostty)"
        );
        assert_eq!(
            describe(Pictures::Blocks),
            "half blocks (the option says so)"
        );
        // Asked once: what is known stays, and `blocks` never asks.
        detect(Pictures::Auto);
        assert_eq!(state(), State::Yes(Terminal::Ghostty));
        store(State::Unknown);
        detect(Pictures::Blocks);
        assert_eq!(state(), State::Unknown);
    }
}
