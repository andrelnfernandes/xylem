//! What the viewer and the process that reads a report say to each other:
//! one request and one answer, each a frame
//! (`crate::viewer::worker::frames`).
//!
//! The answer comes from a process that read a hostile file. Its events are
//! taken only if they are of the kinds a report is made of, each text in
//! UTF-8 and within the frame; what the texts say is cleaned by the viewer
//! when the document is built, as with any text.

use std::io;

use pulldown_cmark::{Alignment, CodeBlockKind, CowStr, Event, HeadingLevel, Tag, TagEnd};

use crate::viewer::doc_events::{Events, Report};
use crate::viewer::pdf::protocol::{Fields, bad};

/// The most bytes of a file sent in a request; a longer file is read by the
/// process from the file itself, or reported on by its start.
pub const MAX_DATA: usize = 64 << 20;

/// The longest name of a file in a request.
pub const MAX_NAME: usize = 4096;

/// The largest request.
pub const MAX_REQUEST: u32 = (MAX_DATA + MAX_NAME + 64) as u32;

/// The largest answer: a report over it is cut.
pub const MAX_ANSWER: u32 = 64 << 20;

/// The most events of an answer.
pub const MAX_EVENTS: usize = 1_000_000;

/// The longest text of an answer that is a refusal.
pub const MAX_ERROR: usize = 512;

/// The most columns of a table in a report.
const MAX_COLUMNS: usize = 4096;

/// What the process is asked to read.
#[derive(Debug, PartialEq, Eq)]
pub enum Request<'a> {
    /// The certificates and keys in `data`, a file called `name`, with
    /// `now` (seconds since 1970) to tell what has expired.
    Certs {
        name: &'a str,
        now: i64,
        data: &'a [u8],
    },
    /// The executable in `data`; `cut` says the file goes on after it.
    Binary { cut: bool, data: &'a [u8] },
    /// The executable in the file the process was started with, read where
    /// the report needs it, up to `limit` bytes in all.
    BinaryFile { limit: u64 },
    /// The torrent in `data`.
    Torrent { data: &'a [u8] },
}

impl<'a> Request<'a> {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Request::Certs { name, now, data } => {
                out.push(0);
                out.extend_from_slice(&now.to_le_bytes());
                put_text(&mut out, cut(name, MAX_NAME));
                out.extend_from_slice(data);
            }
            Request::Binary { cut, data } => {
                out.push(1);
                out.push(u8::from(*cut));
                out.extend_from_slice(data);
            }
            Request::BinaryFile { limit } => {
                out.push(2);
                out.extend_from_slice(&limit.to_le_bytes());
            }
            Request::Torrent { data } => {
                out.push(3);
                out.extend_from_slice(data);
            }
        }
        out
    }

    pub fn decode(frame: &'a [u8]) -> io::Result<Request<'a>> {
        let mut f = Fields::new(frame);
        match f.u8()? {
            0 => {
                let now = f.u64()? as i64;
                let len = f.u32()? as usize;
                if len > MAX_NAME {
                    return Err(bad("name too long"));
                }
                let name = std::str::from_utf8(f.take(len)?).map_err(|_| bad("name"))?;
                Ok(Request::Certs {
                    name,
                    now,
                    data: f.bytes,
                })
            }
            1 => {
                let cut = flag(f.u8()?)?;
                Ok(Request::Binary { cut, data: f.bytes })
            }
            2 => {
                let limit = f.u64()?;
                f.end()?;
                Ok(Request::BinaryFile { limit })
            }
            3 => Ok(Request::Torrent { data: f.bytes }),
            _ => Err(bad("not a request")),
        }
    }
}

fn flag(b: u8) -> io::Result<bool> {
    match b {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(bad("flag")),
    }
}

/// `text` up to `max` bytes, cut between characters.
fn cut(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

/// What the process answers.
pub enum Answer {
    Report(Report),
    /// Why there is no report, in words for the viewer's note.
    Refused(String),
}

/// A text of the process as the note shows it: printable ASCII, cut.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(MAX_ERROR)
        .collect()
}

const HEADINGS: [HeadingLevel; 6] = [
    HeadingLevel::H1,
    HeadingLevel::H2,
    HeadingLevel::H3,
    HeadingLevel::H4,
    HeadingLevel::H5,
    HeadingLevel::H6,
];

const ALIGNMENTS: [Alignment; 4] = [
    Alignment::None,
    Alignment::Left,
    Alignment::Center,
    Alignment::Right,
];

fn heading(level: HeadingLevel) -> u8 {
    HEADINGS.iter().position(|l| *l == level).unwrap_or(0) as u8
}

/// Writes one event; `false` for an event no report is made of.
fn put_event(out: &mut Vec<u8>, event: &Event<'_>) -> bool {
    match event {
        Event::Text(s) => {
            out.push(0);
            put_text(out, s);
        }
        Event::Code(s) => {
            out.push(1);
            put_text(out, s);
        }
        Event::HardBreak => out.push(2),
        Event::SoftBreak => out.push(3),
        Event::Rule => out.push(4),
        Event::Start(tag) => match tag {
            Tag::Paragraph => out.push(10),
            Tag::Heading {
                level,
                id: None,
                classes,
                attrs,
            } if classes.is_empty() && attrs.is_empty() => {
                out.push(11);
                out.push(heading(*level));
            }
            Tag::Strong => out.push(12),
            Tag::Emphasis => out.push(13),
            Tag::Strikethrough => out.push(14),
            Tag::List(None) => out.push(15),
            Tag::List(Some(first)) => {
                out.push(16);
                out.extend_from_slice(&first.to_le_bytes());
            }
            Tag::Item => out.push(17),
            Tag::CodeBlock(CodeBlockKind::Indented) => out.push(18),
            Tag::CodeBlock(CodeBlockKind::Fenced(language)) => {
                out.push(19);
                put_text(out, language);
            }
            Tag::Table(aligns) if aligns.len() <= MAX_COLUMNS => {
                out.push(20);
                out.extend_from_slice(&(aligns.len() as u32).to_le_bytes());
                for a in aligns {
                    out.push(ALIGNMENTS.iter().position(|x| x == a).unwrap_or(0) as u8);
                }
            }
            Tag::TableHead => out.push(21),
            Tag::TableRow => out.push(22),
            Tag::TableCell => out.push(23),
            _ => return false,
        },
        Event::End(tag) => match tag {
            TagEnd::Paragraph => out.push(30),
            TagEnd::Heading(level) => {
                out.push(31);
                out.push(heading(*level));
            }
            TagEnd::Strong => out.push(32),
            TagEnd::Emphasis => out.push(33),
            TagEnd::Strikethrough => out.push(34),
            TagEnd::List(numbered) => {
                out.push(35);
                out.push(u8::from(*numbered));
            }
            TagEnd::Item => out.push(36),
            TagEnd::CodeBlock => out.push(37),
            TagEnd::Table => out.push(38),
            TagEnd::TableHead => out.push(39),
            TagEnd::TableRow => out.push(40),
            TagEnd::TableCell => out.push(41),
            _ => return false,
        },
        _ => return false,
    }
    true
}

fn text(f: &mut Fields<'_>) -> io::Result<CowStr<'static>> {
    let len = f.u32()? as usize;
    let s = std::str::from_utf8(f.take(len)?).map_err(|_| bad("text not UTF-8"))?;
    Ok(CowStr::from(s.to_string()))
}

fn level(f: &mut Fields<'_>) -> io::Result<HeadingLevel> {
    HEADINGS
        .get(usize::from(f.u8()?))
        .copied()
        .ok_or_else(|| bad("heading"))
}

fn event(f: &mut Fields<'_>) -> io::Result<Event<'static>> {
    Ok(match f.u8()? {
        0 => Event::Text(text(f)?),
        1 => Event::Code(text(f)?),
        2 => Event::HardBreak,
        3 => Event::SoftBreak,
        4 => Event::Rule,
        10 => Event::Start(Tag::Paragraph),
        11 => Event::Start(Tag::Heading {
            level: level(f)?,
            id: None,
            classes: Vec::new(),
            attrs: Vec::new(),
        }),
        12 => Event::Start(Tag::Strong),
        13 => Event::Start(Tag::Emphasis),
        14 => Event::Start(Tag::Strikethrough),
        15 => Event::Start(Tag::List(None)),
        16 => Event::Start(Tag::List(Some(f.u64()?))),
        17 => Event::Start(Tag::Item),
        18 => Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)),
        19 => Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(text(f)?))),
        20 => {
            let n = f.count(MAX_COLUMNS, 1)?;
            let mut aligns = Vec::with_capacity(n);
            for _ in 0..n {
                let a = ALIGNMENTS.get(usize::from(f.u8()?));
                aligns.push(*a.ok_or_else(|| bad("alignment"))?);
            }
            Event::Start(Tag::Table(aligns))
        }
        21 => Event::Start(Tag::TableHead),
        22 => Event::Start(Tag::TableRow),
        23 => Event::Start(Tag::TableCell),
        30 => Event::End(TagEnd::Paragraph),
        31 => Event::End(TagEnd::Heading(level(f)?)),
        32 => Event::End(TagEnd::Strong),
        33 => Event::End(TagEnd::Emphasis),
        34 => Event::End(TagEnd::Strikethrough),
        35 => Event::End(TagEnd::List(flag(f.u8()?)?)),
        36 => Event::End(TagEnd::Item),
        37 => Event::End(TagEnd::CodeBlock),
        38 => Event::End(TagEnd::Table),
        39 => Event::End(TagEnd::TableHead),
        40 => Event::End(TagEnd::TableRow),
        41 => Event::End(TagEnd::TableCell),
        _ => return Err(bad("not an event of a report")),
    })
}

impl Answer {
    /// The answer as a frame. A report longer than [`MAX_ANSWER`] or with
    /// more than [`MAX_EVENTS`] events is sent up to there, and cut; one
    /// with an event no report is made of is a refusal.
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Answer::Report(report) => {
                let mut out = vec![0, u8::from(report.cut), 0, 0, 0, 0];
                let mut sent: u32 = 0;
                let mut cut = report.cut;
                for (event, _) in &report.events {
                    let before = out.len();
                    if !put_event(&mut out, event) {
                        return Answer::Refused(NOT_SENT.into()).encode();
                    }
                    if out.len() > MAX_ANSWER as usize || sent as usize >= MAX_EVENTS {
                        out.truncate(before);
                        cut = true;
                        break;
                    }
                    sent += 1;
                }
                out[1] = u8::from(cut);
                out[2..6].copy_from_slice(&sent.to_le_bytes());
                out
            }
            Answer::Refused(why) => {
                let mut out = vec![1];
                out.extend_from_slice(plain(why).as_bytes());
                out
            }
        }
    }

    pub fn decode(frame: &[u8]) -> io::Result<Answer> {
        let mut f = Fields::new(frame);
        match f.u8()? {
            0 => {
                let cut = flag(f.u8()?)?;
                let n = f.count(MAX_EVENTS, 1)?;
                let mut events: Events = Vec::with_capacity(n);
                for _ in 0..n {
                    events.push((event(&mut f)?, 0..0));
                }
                f.end()?;
                Ok(Answer::Report(Report { events, cut }))
            }
            1 => {
                if f.bytes.len() > MAX_ERROR {
                    return Err(bad("text too long"));
                }
                let text = std::str::from_utf8(f.bytes).map_err(|_| bad("text not UTF-8"))?;
                Ok(Answer::Refused(plain(text)))
            }
            _ => Err(bad("not an answer")),
        }
    }
}

/// What a report with an event that cannot be sent is answered with.
pub const NOT_SENT: &str = "The report has a part that cannot be sent";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::doc_events::DocEvents;

    fn every_event() -> DocEvents {
        let mut d = DocEvents::new(1000);
        d.heading(1, "Title");
        d.heading(6, "Small");
        d.paragraph("one\ntwo");
        d.field("Key", "value");
        d.styled("s", crate::viewer::doc_events::Look::Strike);
        d.styled("u", crate::viewer::doc_events::Look::Underline);
        d.code("a `code`");
        d.code_block("", "indented");
        d.code_block("rust", "fn x() {}");
        d.rule();
        d.start_list(false);
        d.item("a");
        d.end_list(false);
        d.start_list(true);
        d.item("b");
        d.end_list(true);
        d.table(&["k".into(), "v".into()], &[vec!["1".into(), "2".into()]]);
        d.push(Event::SoftBreak);
        d
    }

    fn sent(report: Report) -> Report {
        match Answer::decode(&Answer::Report(report).encode()).unwrap() {
            Answer::Report(r) => r,
            Answer::Refused(why) => panic!("{why}"),
        }
    }

    #[test]
    fn every_event_a_report_is_made_of_comes_back_as_it_was_sent() {
        let d = every_event();
        let events = d.events.clone();
        let back = sent(Report {
            events: d.events,
            cut: true,
        });
        assert!(back.cut);
        assert_eq!(back.events, events);
    }

    #[test]
    fn an_event_no_report_is_made_of_is_a_refusal() {
        let mut d = DocEvents::new(10);
        d.push(Event::Html(CowStr::from("<b>")));
        let frame = Answer::Report(Report {
            events: d.events,
            cut: false,
        })
        .encode();
        let Answer::Refused(why) = Answer::decode(&frame).unwrap() else {
            panic!("sent");
        };
        assert_eq!(why, NOT_SENT);
    }

    #[test]
    fn a_report_over_the_most_events_is_cut_there() {
        let mut d = DocEvents::new(MAX_EVENTS + 10);
        for _ in 0..MAX_EVENTS + 10 {
            d.rule();
        }
        let back = sent(Report {
            events: d.events,
            cut: false,
        });
        assert!(back.cut);
        assert_eq!(back.events.len(), MAX_EVENTS);
    }

    #[test]
    fn a_request_comes_back_as_it_was_sent() {
        for request in [
            Request::Certs {
                name: "known_hosts",
                now: -5,
                data: b"ssh-ed25519 AAAA",
            },
            Request::Binary {
                cut: true,
                data: b"\x7fELF",
            },
            Request::BinaryFile { limit: 256 << 20 },
            Request::Torrent {
                data: b"d4:infodee",
            },
        ] {
            assert_eq!(Request::decode(&request.encode()).unwrap(), request);
        }
        assert!(Request::decode(&[]).is_err());
        assert!(Request::decode(&[9]).is_err());
        assert!(Request::decode(&[1, 2]).is_err());
        // A name longer than the frame, and one over the longest.
        assert!(Request::decode(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0]).is_err());
        let long = "n".repeat(MAX_NAME + 9);
        let frame = Request::Certs {
            name: &long,
            now: 0,
            data: b"",
        }
        .encode();
        let Request::Certs { name, .. } = Request::decode(&frame).unwrap() else {
            panic!("another request");
        };
        assert_eq!(name.len(), MAX_NAME);
    }

    /// The inputs kept for the fuzzer are what they are named for. The
    /// folder is not in the package that goes to crates.io.
    #[test]
    fn the_inputs_kept_for_the_fuzzer_are_a_report_a_refusal_and_a_request() {
        let seeds =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds/report_protocol");
        if !seeds.is_dir() {
            return;
        }
        let read = |name: &str| std::fs::read(seeds.join(name)).unwrap();
        let Answer::Report(report) = Answer::decode(&read("report")).unwrap() else {
            panic!("not a report");
        };
        assert_eq!(report.events.len(), 37);
        assert!(matches!(
            Answer::decode(&read("refused")).unwrap(),
            Answer::Refused(_)
        ));
        assert!(matches!(
            Request::decode(&read("request")).unwrap(),
            Request::Certs {
                name: "cert.pem",
                ..
            }
        ));
    }

    #[test]
    fn an_answer_that_is_not_one_is_refused() {
        assert!(Answer::decode(&[]).is_err());
        assert!(Answer::decode(&[7]).is_err());
        // More events than the frame holds.
        assert!(Answer::decode(&[0, 0, 9, 0, 0, 0, 2]).is_err());
        // An event of no kind, a text that is not UTF-8, bytes left over.
        assert!(Answer::decode(&[0, 0, 1, 0, 0, 0, 99]).is_err());
        assert!(Answer::decode(&[0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0xff]).is_err());
        assert!(Answer::decode(&[0, 0, 1, 0, 0, 0, 2, 2]).is_err());
        // A refusal shows only plain text.
        let mut frame = vec![1];
        frame.extend_from_slice("bad \u{1b}[31mfile".as_bytes());
        let Answer::Refused(why) = Answer::decode(&frame).unwrap() else {
            panic!("a report");
        };
        assert_eq!(why, "bad [31mfile");
    }
}
