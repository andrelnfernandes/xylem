//! The XHTML of a chapter read into blocks of styled text: paragraphs,
//! headings, quotes, list items, preformatted text and rules, each with the
//! runs of its text that are bold, italic, raised and so on.
//!
//! This is the user agent's own idea of HTML, before any CSS of the book
//! (stage 2): `<h2>` is a heading, `<em>` is italic. What is not text (the
//! head, scripts, styles) is left out, and images too, for now.

use std::ops::Range;
use std::time::Instant;

use crate::viewer::package::{Ev, Xml};

/// The most blocks of a chapter, the most bytes of the text of one block, and
/// of all the blocks of a chapter.
pub const MAX_BLOCKS: usize = 100_000;
pub const MAX_BLOCK_TEXT: usize = 64 * 1024;
pub const MAX_CHAPTER_TEXT: usize = 8 << 20;

/// How a run of text looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    pub sup: bool,
    pub sub: bool,
    pub underline: bool,
    pub strike: bool,
    pub small: bool,
}

/// What a block is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Paragraph,
    /// From 1 to 6.
    Heading(u8),
    Quote,
    /// An item of a list, its marker at the start of its text.
    Item,
    /// Text whose spaces and line ends are kept.
    Pre,
    /// A horizontal rule; no text.
    Rule,
}

/// A block of text: its kind, its text, and the runs of it, in order and
/// covering it all, each with its look.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    pub runs: Vec<(Range<usize>, Look)>,
}

/// The blocks of a chapter, or why its XHTML cannot be read.
pub fn read(xhtml: &str, deadline: Instant) -> Result<Vec<Block>, String> {
    let mut xml = Xml::html(xhtml, deadline);
    let mut r = Reader::default();
    while let Some(ev) = xml.next()? {
        if r.blocks.len() >= MAX_BLOCKS || r.total >= MAX_CHAPTER_TEXT {
            break;
        }
        match ev {
            Ev::Start(name, _) => r.start(&name),
            Ev::Empty(name, _) => r.empty(&name),
            Ev::End(name) => r.end(&name),
            Ev::Text(text) => r.text(&text),
        }
    }
    r.flush();
    Ok(r.blocks)
}

/// The elements that make a block of their own.
fn block_kind(name: &str) -> Option<Kind> {
    Some(match name {
        "p" | "div" | "section" | "article" | "header" | "footer" | "aside" | "nav" | "main"
        | "figure" | "figcaption" | "caption" | "td" | "th" | "dt" | "dd" | "address"
        | "center" | "body" => Kind::Paragraph,
        "h1" => Kind::Heading(1),
        "h2" => Kind::Heading(2),
        "h3" => Kind::Heading(3),
        "h4" => Kind::Heading(4),
        "h5" => Kind::Heading(5),
        "h6" => Kind::Heading(6),
        "blockquote" => Kind::Quote,
        "li" => Kind::Item,
        "pre" => Kind::Pre,
        _ => return None,
    })
}

/// What an inline element changes in the look.
fn styled(name: &str, look: &mut Look) -> bool {
    match name {
        "b" | "strong" => look.bold = true,
        "i" | "em" | "cite" | "var" | "dfn" => look.italic = true,
        "code" | "tt" | "kbd" | "samp" => look.mono = true,
        "sup" => look.sup = true,
        "sub" => look.sub = true,
        "u" | "ins" => look.underline = true,
        "s" | "strike" | "del" => look.strike = true,
        "small" => look.small = true,
        _ => return false,
    }
    true
}

/// Elements whose text is never shown.
fn hidden(name: &str) -> bool {
    matches!(
        name,
        "head" | "script" | "style" | "title" | "template" | "noscript"
    )
}

#[derive(Default)]
struct Reader {
    blocks: Vec<Block>,
    /// The kinds of the blocks open, the innermost last.
    kinds: Vec<Kind>,
    /// The looks of the inline elements open, by their names.
    looks: Vec<(String, Look)>,
    /// How deep inside hidden elements.
    hidden: usize,
    /// The marker of the next item, and how many items each open list had.
    lists: Vec<(bool, usize)>,
    text: String,
    runs: Vec<(Range<usize>, Look)>,
    /// A space is owed before the next word.
    space: bool,
    total: usize,
}

impl Reader {
    fn look(&self) -> Look {
        self.looks.last().map(|(_, l)| *l).unwrap_or_default()
    }

    fn kind(&self) -> Kind {
        self.kinds.last().copied().unwrap_or(Kind::Paragraph)
    }

    fn start(&mut self, name: &str) {
        if hidden(name) {
            self.hidden += 1;
            return;
        }
        match name {
            "ol" | "ul" => {
                self.flush();
                self.lists.push((name == "ol", 0));
                return;
            }
            "br" => return self.push("\n"),
            "hr" => return self.empty(name),
            _ => {}
        }
        if let Some(kind) = block_kind(name) {
            self.flush();
            // Inside a quote, the paragraphs are the quote's.
            let kind = match (kind, self.kind()) {
                (Kind::Paragraph, Kind::Quote) => Kind::Quote,
                (Kind::Paragraph, Kind::Item) => Kind::Item,
                (kind, _) => kind,
            };
            self.kinds.push(kind);
            if kind == Kind::Item && name == "li" {
                let marker = match self.lists.last_mut() {
                    Some((true, n)) => {
                        *n += 1;
                        format!("{n}. ")
                    }
                    _ => "\u{2022} ".to_string(),
                };
                self.push(&marker);
            }
            return;
        }
        let mut look = self.look();
        if styled(name, &mut look) {
            self.looks.push((name.to_string(), look));
        }
    }

    fn empty(&mut self, name: &str) {
        match name {
            "br" => self.push("\n"),
            "hr" => {
                self.flush();
                self.blocks.push(Block {
                    kind: Kind::Rule,
                    text: String::new(),
                    runs: Vec::new(),
                });
            }
            _ => {}
        }
    }

    fn end(&mut self, name: &str) {
        if hidden(name) {
            self.hidden = self.hidden.saturating_sub(1);
            return;
        }
        if matches!(name, "ol" | "ul") {
            self.flush();
            self.lists.pop();
            return;
        }
        if block_kind(name).is_some() {
            self.flush();
            self.kinds.pop();
            return;
        }
        if let Some(at) = self.looks.iter().rposition(|(n, _)| n == name) {
            self.looks.truncate(at);
        }
    }

    fn text(&mut self, text: &str) {
        if self.hidden > 0 {
            return;
        }
        if self.kind() == Kind::Pre {
            return self.push(text);
        }
        for (i, word) in text
            .split(|c: char| c.is_whitespace() && c != '\u{a0}')
            .enumerate()
        {
            // Each piece after the first had white space before it.
            if i > 0 {
                self.space = true;
            }
            if word.is_empty() {
                continue;
            }
            if self.space && !self.text.is_empty() && !self.text.ends_with(['\n', ' ']) {
                // The space between two words goes with the word before.
                let before = self.runs.last().map(|(_, l)| *l).unwrap_or_default();
                self.push_as(" ", before);
            }
            self.space = false;
            self.push(word);
            self.space = false;
        }
        // A text ending in a space owes one to the next.
        if text.ends_with(|c: char| c.is_whitespace() && c != '\u{a0}') {
            self.space = true;
        }
    }

    /// Adds `s` to the block being read, in the look of the moment.
    fn push(&mut self, s: &str) {
        self.push_as(s, self.look());
    }

    fn push_as(&mut self, s: &str, look: Look) {
        let room = MAX_BLOCK_TEXT.saturating_sub(self.text.len());
        let s = cut(s, room);
        if s.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(s);
        self.total += s.len();
        match self.runs.last_mut() {
            Some((range, l)) if *l == look => range.end = self.text.len(),
            _ => self.runs.push((start..self.text.len(), look)),
        }
    }

    /// Ends the block being read, if it has text.
    fn flush(&mut self) {
        self.space = false;
        let trimmed = self.text.trim_end_matches([' ', '\n']).len();
        if trimmed == 0 {
            self.text.clear();
            self.runs.clear();
            return;
        }
        let mut text = std::mem::take(&mut self.text);
        text.truncate(trimmed);
        let mut runs = std::mem::take(&mut self.runs);
        runs.retain_mut(|(range, _)| {
            range.end = range.end.min(trimmed);
            range.start < range.end
        });
        self.blocks.push(Block {
            kind: self.kind(),
            text,
            runs,
        });
    }
}

/// `s` cut to at most `room` bytes, at a character boundary.
fn cut(s: &str, room: usize) -> &str {
    if s.len() <= room {
        return s;
    }
    let mut end = room;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn blocks(body: &str) -> Vec<Block> {
        let xhtml = format!(
            "<?xml version=\"1.0\"?><html xmlns=\"http://www.w3.org/1999/xhtml\">\
             <head><title>T</title><style>p {{ color: red }}</style></head><body>{body}</body></html>"
        );
        read(&xhtml, Instant::now() + Duration::from_secs(5)).unwrap()
    }

    fn looked(b: &Block, look: impl Fn(&Look) -> bool) -> Vec<&str> {
        b.runs
            .iter()
            .filter(|(_, l)| look(l))
            .map(|(r, _)| b.text[r.clone()].trim())
            .collect()
    }

    #[test]
    fn a_chapter_reads_into_blocks_with_their_looks() {
        let b = blocks(
            "<h1>Chapter  One</h1>\n<p>It was <em>a dark</em> and <b>stormy</b>\n night.</p>\
             <p>H<sub>2</sub>O and E = mc<sup>2</sup>, <code>x</code>.</p><hr/>\
             <blockquote><p>A quote.</p></blockquote>",
        );
        let kinds: Vec<Kind> = b.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            [
                Kind::Heading(1),
                Kind::Paragraph,
                Kind::Paragraph,
                Kind::Rule,
                Kind::Quote
            ]
        );
        assert_eq!(b[0].text, "Chapter One");
        assert_eq!(b[1].text, "It was a dark and stormy night.");
        assert_eq!(looked(&b[1], |l| l.italic), ["a dark"]);
        assert_eq!(looked(&b[1], |l| l.bold), ["stormy"]);
        assert_eq!(looked(&b[2], |l| l.sub), ["2"]);
        assert_eq!(looked(&b[2], |l| l.sup), ["2"]);
        assert_eq!(looked(&b[2], |l| l.mono), ["x"]);
        // The runs cover the text, in order.
        for block in &b {
            let mut at = 0;
            for (range, _) in &block.runs {
                assert_eq!(range.start, at, "{block:?}");
                at = range.end;
            }
            assert_eq!(at, block.text.len(), "{block:?}");
        }
    }

    #[test]
    fn lists_get_markers_and_hidden_things_stay_out() {
        let b = blocks(
            "<ol><li>one</li><li>two</li></ol><ul><li>dot</li></ul>\
             <script>alert(1)</script><p>after<br/>break</p><pre>a  b\n c</pre>",
        );
        let texts: Vec<&str> = b.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "1. one",
                "2. two",
                "\u{2022} dot",
                "after\nbreak",
                "a  b\n c"
            ]
        );
        assert_eq!(b[4].kind, Kind::Pre);
    }

    #[test]
    fn a_hostile_chapter_keeps_to_the_ceilings() {
        let long = "word ".repeat(40_000);
        let b = blocks(&format!("<p>{long}</p>"));
        assert!(b[0].text.len() <= MAX_BLOCK_TEXT);
        // A DTD is refused, as everywhere.
        let dtd = "<!DOCTYPE x [<!ENTITY a \"b\">]><html><body><p>&a;</p></body></html>";
        assert!(read(dtd, Instant::now() + Duration::from_secs(5)).is_err());
    }
}
