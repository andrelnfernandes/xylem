//! The elements of a chapter, each with the style the CSS gave it
//! ([`super::css`]), turned into blocks of styled text: a block for each
//! element that is one (`display: block` or `list-item`), with the runs of
//! its text set in the style of the inline elements they are in, the margins
//! of the blocks around it, and its breaks. An image is a block of its own,
//! by the address the book gives it (stage 4).

use std::ops::Range;

use super::css::{Align, Display, Raise, Style, Transform};
use super::tree::{Child, Tree};

/// The most blocks of a chapter, the most bytes of the text of one block, and
/// of all the blocks of a chapter.
pub const MAX_BLOCKS: usize = 100_000;
pub const MAX_BLOCK_TEXT: usize = 64 * 1024;
pub const MAX_CHAPTER_TEXT: usize = 8 << 20;
/// How deep the elements are followed.
pub const MAX_DEPTH: usize = 256;

/// How a run of text is set.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The families asked for, lower case, generic ones included.
    pub family: Vec<String>,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    pub small_caps: bool,
    pub underline: bool,
    pub strike: bool,
    pub raise: Raise,
    pub letter_spacing: f32,
}

impl Run {
    fn of(s: &Style) -> Run {
        Run {
            family: s.family.clone(),
            size: s.size,
            weight: s.weight,
            italic: s.italic,
            small_caps: s.small_caps,
            underline: s.underline,
            strike: s.strike,
            raise: s.raise,
            letter_spacing: s.letter_spacing,
        }
    }
}

/// What a block is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    /// A horizontal rule; no text.
    Rule,
    /// An image: its address in the book is the text of the block, and its
    /// size in pixels `picture`, once the book found it.
    Image,
}

/// How a block is laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub align: Align,
    /// The first line's indent, in pixels.
    pub indent: f32,
    /// The height of a line, in pixels.
    pub line: f32,
    /// The size of its text, in pixels.
    pub size: f32,
    /// Its edges inside the text column, in pixels.
    pub left: f32,
    pub right: f32,
    /// The room above it, in pixels.
    pub above: f32,
    /// A new page before it.
    pub break_before: bool,
    /// A heading (1 to 6), kept with what follows.
    pub heading: Option<u8>,
}

/// A block: its kind, its text, the runs of the text (in order, covering it
/// all) and how it is laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    pub runs: Vec<(Range<usize>, Run)>,
    pub look: Look,
    /// An image: its size in pixels, when it is in the book and read.
    pub picture: Option<(u32, u32)>,
}

/// The longest address of an image taken.
const MAX_ADDRESS: usize = 2048;

/// The blocks of a chapter whose elements have `styles`.
pub fn blocks(tree: &Tree, styles: &[Style]) -> Vec<Block> {
    let mut b = Builder {
        tree,
        styles,
        blocks: Vec::new(),
        text: String::new(),
        runs: Vec::new(),
        look: None,
        above: 0.0,
        break_before: false,
        left: 0.0,
        right: 0.0,
        lists: Vec::new(),
        space: false,
        total: 0,
    };
    if !tree.elements.is_empty() {
        b.element(0, 0);
    }
    b.flush();
    b.blocks
}

struct Builder<'a> {
    tree: &'a Tree,
    styles: &'a [Style],
    blocks: Vec<Block>,
    text: String,
    runs: Vec<(Range<usize>, Run)>,
    /// How the block being read is laid out: that of the innermost block
    /// element around it.
    look: Option<Look>,
    /// The room owed above the next block, and a break owed before it.
    above: f32,
    break_before: bool,
    /// The margins of the blocks open, added up.
    left: f32,
    right: f32,
    /// The lists open: numbered or not, and how many items so far.
    lists: Vec<(bool, usize)>,
    /// A space is owed before the next word.
    space: bool,
    total: usize,
}

fn heading(name: &str) -> Option<u8> {
    match name {
        "h1" => Some(1),
        "h2" => Some(2),
        "h3" => Some(3),
        "h4" => Some(4),
        "h5" => Some(5),
        "h6" => Some(6),
        _ => None,
    }
}

impl Builder<'_> {
    fn full(&self) -> bool {
        self.blocks.len() >= MAX_BLOCKS || self.total >= MAX_CHAPTER_TEXT
    }

    fn element(&mut self, i: usize, depth: usize) {
        if depth > MAX_DEPTH || self.full() {
            return;
        }
        let st = &self.styles[i];
        let name = self.tree.elements[i].name.as_str();
        // An SVG is not drawn, but the images inside it are (a cover is often
        // an `<image>` in an `<svg>`).
        if name == "svg" && st.display == Display::None {
            return self.svg_images(i, i, depth);
        }
        if st.display == Display::None {
            return;
        }
        match name {
            "br" => return self.push("\n", st),
            "hr" => {
                self.flush();
                let mut look = self.look_of(st);
                look.above = self.above.max(st.margin[0]);
                self.blocks.push(Block {
                    kind: Kind::Rule,
                    text: String::new(),
                    runs: Vec::new(),
                    look,
                    picture: None,
                });
                self.above = st.margin[2];
                return;
            }
            "img" | "image" => {
                let src = if name == "img" {
                    self.tree.attr(i, "src")
                } else {
                    self.tree.attr(i, "href")
                };
                let Some(src) = src.map(str::trim).filter(|s| !s.is_empty()) else {
                    return;
                };
                return self.image(cut(src, MAX_ADDRESS).to_string(), i);
            }
            _ => {}
        }
        let block = matches!(st.display, Display::Block | Display::ListItem);
        if !block {
            return self.children(i, depth);
        }
        self.flush();
        self.above = self.above.max(st.margin[0]);
        self.break_before |= st.break_before;
        self.left += st.margin[3];
        self.right += st.margin[1];
        let list = matches!(name, "ol" | "ul");
        if list {
            self.lists.push((name == "ol", 0));
        }
        let outer = self.look.replace(Look {
            heading: heading(name),
            ..self.look_of(st)
        });
        if st.display == Display::ListItem {
            let marker = match self.lists.last_mut() {
                Some((true, n)) => {
                    *n += 1;
                    format!("{n}. ")
                }
                _ => "\u{2022} ".to_string(),
            };
            self.push(&marker, st);
        }
        self.children(i, depth);
        self.flush();
        self.look = outer;
        if list {
            self.lists.pop();
        }
        self.left -= st.margin[3];
        self.right -= st.margin[1];
        self.above = self.above.max(st.margin[2]);
        self.break_before |= st.break_after;
    }

    /// The `<image>` elements inside the SVG `svg`, each a block in the
    /// style of the SVG.
    fn svg_images(&mut self, svg: usize, i: usize, depth: usize) {
        if depth > MAX_DEPTH || self.full() {
            return;
        }
        for child in &self.tree.elements[i].children {
            let Child::Element(e) = *child else { continue };
            if self.tree.elements[e].name == "image" {
                if let Some(src) = self.tree.attr(e, "href").map(str::trim)
                    && !src.is_empty()
                {
                    let src = cut(src, MAX_ADDRESS).to_string();
                    self.image(src, svg);
                }
            } else {
                self.svg_images(svg, e, depth + 1);
            }
        }
    }

    /// An image at `src`, a block of its own in the style of element `i`.
    fn image(&mut self, src: String, i: usize) {
        let st = &self.styles[i];
        self.flush();
        let mut look = self.look_of(st);
        look.above = self.above.max(st.margin[0]);
        look.break_before = std::mem::take(&mut self.break_before) || st.break_before;
        self.blocks.push(Block {
            kind: Kind::Image,
            text: src,
            runs: Vec::new(),
            look,
            picture: None,
        });
        self.above = st.margin[2];
        self.break_before = st.break_after;
    }

    fn children(&mut self, i: usize, depth: usize) {
        let st = &self.styles[i];
        for child in &self.tree.elements[i].children {
            match child {
                Child::Element(e) => self.element(*e, depth + 1),
                Child::Text(t) => self.text(t, st),
            }
        }
    }

    /// How a block in style `st` is laid out, where the blocks open put it.
    fn look_of(&self, st: &Style) -> Look {
        Look {
            align: st.align,
            indent: st.indent,
            line: st.line_px(),
            size: st.size,
            left: self.left,
            right: self.right,
            above: 0.0,
            break_before: false,
            heading: None,
        }
    }

    fn text(&mut self, text: &str, st: &Style) {
        let text = match st.transform {
            Transform::None => std::borrow::Cow::Borrowed(text),
            Transform::Upper => text.to_uppercase().into(),
            Transform::Lower => text.to_lowercase().into(),
            Transform::Capitalize => capitalize(text).into(),
        };
        if st.pre {
            return self.push(&text, st);
        }
        let white = |c: char| c.is_whitespace() && c != '\u{a0}';
        for (n, word) in text.split(white).enumerate() {
            // Each piece after the first had white space before it.
            if n > 0 {
                self.space = true;
            }
            if word.is_empty() {
                continue;
            }
            if self.space && !self.text.is_empty() && !self.text.ends_with(['\n', ' ']) {
                // The space between two words goes with the word before.
                let before = self.runs.last().map(|(_, r)| r.clone());
                match before {
                    Some(run) => self.push_run(" ", run),
                    None => self.push(" ", st),
                }
            }
            self.space = false;
            self.push(word, st);
        }
        if text.ends_with(white) {
            self.space = true;
        }
    }

    fn push(&mut self, s: &str, st: &Style) {
        self.push_run(s, Run::of(st));
    }

    fn push_run(&mut self, s: &str, run: Run) {
        let room = MAX_BLOCK_TEXT.saturating_sub(self.text.len());
        let s = cut(s, room);
        if s.is_empty() {
            return;
        }
        let start = self.text.len();
        self.text.push_str(s);
        self.total += s.len();
        match self.runs.last_mut() {
            Some((range, r)) if *r == run => range.end = self.text.len(),
            _ => self.runs.push((start..self.text.len(), run)),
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
        let mut look = self.look.clone().unwrap_or(Look {
            align: Align::Start,
            indent: 0.0,
            line: runs.first().map_or(16.0, |(_, r)| r.size * 1.4),
            size: runs.first().map_or(16.0, |(_, r)| r.size),
            left: self.left,
            right: self.right,
            above: 0.0,
            break_before: false,
            heading: None,
        });
        look.above = self.above;
        look.break_before = self.break_before;
        // The indent is the first line's of the element: text after a block
        // inside it does not take it again.
        if let Some(open) = &mut self.look {
            open.indent = 0.0;
        }
        self.above = 0.0;
        self.break_before = false;
        self.blocks.push(Block {
            kind: Kind::Text,
            text,
            runs,
            look,
            picture: None,
        });
    }
}

/// Each word with its first letter in capitals.
fn capitalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = true;
    for c in text.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            start = false;
        } else {
            out.push(c);
            if c.is_whitespace() {
                start = true;
            }
        }
    }
    out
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
pub mod tests {
    use super::super::css::{self, Base};
    use super::super::tree;
    use super::*;
    use std::time::{Duration, Instant};

    pub const BASE: Base = Base {
        size: 20.0,
        column: 520.0,
        justify: true,
    };

    pub fn chapter_with(body: &str, sheet: &str) -> Vec<Block> {
        let later = Instant::now() + Duration::from_secs(5);
        let t = tree::read(
            &format!(
                "<?xml version=\"1.0\"?><html xmlns=\"http://www.w3.org/1999/xhtml\">\
                 <head><title>T</title><style>p {{ color: red }}</style></head><body>{body}</body></html>"
            ),
            later,
        )
        .unwrap();
        let s = css::styles(&t, &[sheet], BASE, later);
        blocks(&t, &s)
    }

    fn looked(b: &Block, look: impl Fn(&Run) -> bool) -> Vec<&str> {
        b.runs
            .iter()
            .filter(|(_, r)| look(r))
            .map(|(r, _)| b.text[r.clone()].trim())
            .collect()
    }

    #[test]
    fn an_image_is_a_block_of_its_own_by_its_address() {
        let b = chapter_with(
            "<p>Before <img src=\"../Images/a.png\" alt=\"a\"/> after.</p>\
             <svg><image href=\"cover.jpg\"/></svg><img src=\"\"/>",
            "",
        );
        let kinds: Vec<_> = b.iter().map(|b| (b.kind, b.text.as_str())).collect();
        assert_eq!(
            kinds,
            [
                (Kind::Text, "Before"),
                (Kind::Image, "../Images/a.png"),
                (Kind::Text, "after."),
                (Kind::Image, "cover.jpg"),
            ]
        );
        // The book finds its size; until then, none.
        assert!(b.iter().all(|b| b.picture.is_none()));
    }
    #[test]
    fn a_chapter_reads_into_blocks_with_their_looks() {
        let b = chapter_with(
            "<h1>Chapter  One</h1>\n<p>It was <em>a dark</em> and <b>stormy</b>\n night.</p>\
             <p>H<sub>2</sub>O and E = mc<sup>2</sup>, <code>x</code>.</p><hr/>\
             <blockquote><p>A quote.</p></blockquote>",
            "",
        );
        let kinds: Vec<Kind> = b.iter().map(|b| b.kind).collect();
        assert_eq!(
            kinds,
            [Kind::Text, Kind::Text, Kind::Text, Kind::Rule, Kind::Text]
        );
        assert_eq!(b[0].look.heading, Some(1));
        assert_eq!(b[0].text, "Chapter One");
        assert_eq!(b[0].runs[0].1.size, 36.0);
        assert_eq!(b[1].text, "It was a dark and stormy night.");
        assert_eq!(looked(&b[1], |r| r.italic), ["a dark"]);
        assert_eq!(looked(&b[1], |r| r.weight == 700), ["stormy"]);
        assert_eq!(looked(&b[2], |r| r.raise == Raise::Sub), ["2"]);
        assert_eq!(looked(&b[2], |r| r.raise == Raise::Super), ["2"]);
        assert_eq!(looked(&b[2], |r| r.family[0] == "monospace"), ["x"]);
        // Paragraphs touch; the second is indented; the heading has room.
        assert_eq!(b[1].look.indent, 0.0);
        assert_eq!(b[2].look.indent, 30.0);
        assert!(b[0].look.above > 0.0);
        // The quote is set in from both sides.
        assert_eq!((b[4].look.left, b[4].look.right), (40.0, 40.0));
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
    fn the_books_css_sets_the_blocks() {
        let b = chapter_with(
            "<p class=\"epi\">Words.</p><div class=\"hide\">x</div>\
             <h2 class=\"ch\">Two</h2><p class=\"first\">Start <span class=\"sc\">here</span>.</p>",
            ".epi { text-align: right; font-style: italic; margin-left: 30% }
             .hide { display: none } .ch { page-break-before: always; text-transform: uppercase }
             .first { text-indent: 0; margin-top: 2em } .sc { font-variant: small-caps }",
        );
        let texts: Vec<&str> = b.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, ["Words.", "TWO", "Start here."]);
        assert_eq!(b[0].look.align, Align::Right);
        assert_eq!(b[0].look.left, 156.0);
        assert!(b[0].runs[0].1.italic);
        assert!(b[1].look.break_before);
        assert_eq!(b[2].look.indent, 0.0);
        assert_eq!(b[2].look.above, 40.0);
        assert_eq!(looked(&b[2], |r| r.small_caps), ["here"]);
    }

    #[test]
    fn lists_and_hidden_things() {
        let b = chapter_with(
            "<ol><li>one</li><li>two</li></ol><ul><li>dot</li></ul>\
             <script>alert(1)</script><p>after<br/>break</p><pre>a  b\n c</pre>",
            "",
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
    }

    #[test]
    fn a_hostile_chapter_keeps_to_the_ceilings() {
        let long = "word ".repeat(40_000);
        let b = chapter_with(&format!("<p>{long}</p>"), "");
        assert!(b[0].text.len() <= MAX_BLOCK_TEXT);
        let deep = "<div>".repeat(250);
        let b = chapter_with(&format!("{deep}x"), "");
        assert!(b.len() <= 1);
    }
}
