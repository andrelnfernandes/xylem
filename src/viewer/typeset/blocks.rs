//! The elements of a chapter, each with the style the CSS gave it
//! ([`super::css`]), turned into blocks of styled text: a block for each
//! element that is one (`display: block` or `list-item`), with the runs of
//! its text set in the style of the inline elements they are in, the margins
//! of the blocks around it, and its breaks. An image alone in its block is a
//! block of its own; one among words is set in the line, at a U+FFFC that
//! stands for it in the text (stage 4).

use std::ops::Range;

use super::css::{Align, Display, Extent, Float, ListType, Raise, Style, Transform};
use super::tree::{Child, Tree};

/// The most blocks of a chapter, the most bytes of the text of one block, and
/// of all the blocks of a chapter.
pub const MAX_BLOCKS: usize = 100_000;
pub const MAX_BLOCK_TEXT: usize = 64 * 1024;
pub const MAX_CHAPTER_TEXT: usize = 8 << 20;
/// How deep the elements are followed.
pub const MAX_DEPTH: usize = 256;
/// The most images in the lines of one block.
pub const MAX_INLINE_IMAGES: usize = 256;
/// The most links and ids kept of a chapter, and the longest of each kept.
pub const MAX_LINKS: usize = 20_000;
pub const MAX_IDS: usize = 50_000;
const MAX_ID: usize = 256;
/// The most columns of a table laid out as one: a cell past them is a
/// paragraph under the table.
pub const MAX_COLUMNS: usize = 64;

/// What stands for an image in the text of a block.
pub const OBJECT: char = '\u{fffc}';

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
    /// An image alone, its one entry of `images`; no text.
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

/// An image: where it stands in the text of its block (at an [`OBJECT`]),
/// its address, its size in pixels once the book found it, and the size the
/// CSS asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub at: usize,
    pub address: String,
    pub picture: Option<(u32, u32)>,
    pub width: Option<Extent>,
    pub height: Option<Extent>,
    /// Set to a side, the lines going round it: then it has no character in
    /// the text, and `at` is where it comes.
    pub float: Float,
}

/// A link in the text of a block: its bytes there, the address it leads to
/// as the book writes it, and whether it calls a note (`epub:type`
/// `noteref`, a class that says so, or a superscript in it or around it).
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub range: Range<usize>,
    pub href: String,
    pub call: bool,
}

/// A block: its kind, its text, the runs of the text (in order, covering it
/// all), how it is laid out, its images, its links, and the ids of the
/// elements that start in it, each at its byte.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub kind: Kind,
    pub text: String,
    pub runs: Vec<(Range<usize>, Run)>,
    pub look: Look,
    pub images: Vec<Image>,
    pub links: Vec<Link>,
    pub ids: Vec<(String, usize)>,
    /// The element and class of the block element it is in (`p.text`): two
    /// paragraphs of the same style are told by it.
    pub origin: String,
    /// The first block of an item of a list: its marker (`1.`, `•`), set
    /// in the item's style, hung left of the first line, out of the text.
    pub marker: Option<(String, Run)>,
    /// A block in a cell of a table: which cell.
    pub cell: Option<Cell>,
}

/// The cell of a table a block is in: the table (its number in the
/// chapter), its row and first column (from 0), the columns it spans, and
/// the table's edges inside the text column, in pixels. A block is in the
/// innermost table around it; a row of one cell in the first column is no
/// row (a page laid out in a table, a note under a table): its blocks are
/// paragraphs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub table: u32,
    pub row: u32,
    pub col: u16,
    pub span: u16,
    pub left: f32,
    pub right: f32,
}

/// A table being read: its number, the row begun (from 1), the next
/// column, its edges, and how many rows more each column is taken by a
/// cell of a row above (`rowspan`).
struct TableAt {
    number: u32,
    row: u32,
    col: usize,
    left: f32,
    right: f32,
    taken: [u32; MAX_COLUMNS],
}

/// The most rows a cell may span, and the most tables one in another.
const MAX_ROWSPAN: u32 = 1000;
const MAX_TABLE_DEPTH: usize = 16;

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
        images: Vec::new(),
        links: Vec::new(),
        open_links: Vec::new(),
        ids: Vec::new(),
        all_links: 0,
        all_ids: 0,
        floating: Float::None,
        origin: String::new(),
        look: None,
        above: 0.0,
        break_before: false,
        left: 0.0,
        right: 0.0,
        lists: Vec::new(),
        marker: None,
        tables: 0,
        table: Vec::new(),
        cell: None,
        space: false,
        total: 0,
    };
    if !tree.elements.is_empty() {
        b.element(0, 0);
    }
    b.flush();
    let mut blocks = b.blocks;
    rows_of_one_cell(&mut blocks);
    blocks
}

/// The blocks of a row with one cell, in the first column, taken out of
/// their table (one beside a cell of a row above, `rowspan`, stays).
fn rows_of_one_cell(blocks: &mut [Block]) {
    use std::collections::HashMap;
    let mut cols: HashMap<(u32, u32), (u16, bool)> = HashMap::new();
    for c in blocks.iter().filter_map(|b| b.cell) {
        cols.entry((c.table, c.row))
            .and_modify(|(col, more)| *more |= *col != c.col)
            .or_insert((c.col, false));
    }
    for b in blocks.iter_mut() {
        if let Some(c) = b.cell
            && cols
                .get(&(c.table, c.row))
                .is_some_and(|(col, more)| !more && *col == 0)
        {
            b.cell = None;
        }
    }
}

struct Builder<'a> {
    tree: &'a Tree,
    styles: &'a [Style],
    blocks: Vec<Block>,
    text: String,
    runs: Vec<(Range<usize>, Run)>,
    /// The images among its text, each with the element whose style it has.
    images: Vec<(Image, usize)>,
    /// Its links, those still open (where they start, how many blocks there
    /// were then), and the ids that start in it; how many of each so far.
    links: Vec<Link>,
    open_links: Vec<(usize, usize, String, bool)>,
    ids: Vec<(String, usize)>,
    all_links: usize,
    all_ids: usize,
    /// Inside an element set to a side (`float`): its images go there.
    floating: Float,
    /// The element and class of the innermost block element open.
    origin: String,
    /// How the block being read is laid out: that of the innermost block
    /// element around it.
    look: Option<Look>,
    /// The room owed above the next block, and a break owed before it.
    above: f32,
    break_before: bool,
    /// The margins of the blocks open, added up.
    left: f32,
    right: f32,
    /// The lists open: the number of the last item of each.
    lists: Vec<i64>,
    /// The marker of the item begun, for its first block.
    marker: Option<(String, Run)>,
    /// The tables of the chapter so far, those open (the innermost last),
    /// and the cell the reading is in.
    tables: u32,
    table: Vec<TableAt>,
    cell: Option<Cell>,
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
        if st.display == Display::None || is_note(self.tree, i) {
            return;
        }
        if let Some(id) = self.tree.attr(i, "id").map(str::trim)
            && !id.is_empty()
            && self.all_ids < MAX_IDS
            && matches!(st.display, Display::Inline)
        {
            self.all_ids += 1;
            self.ids
                .push((cut(id, MAX_ID).to_string(), self.text.len()));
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
                    images: Vec::new(),
                    links: Vec::new(),
                    ids: std::mem::take(&mut self.ids)
                        .into_iter()
                        .map(|(id, _)| (id, 0))
                        .collect(),
                    origin: self.origin.clone(),
                    marker: None,
                    cell: self.cell,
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
            let outer = self.floating;
            if st.float != Float::None {
                self.floating = st.float;
            }
            self.inline(i, depth);
            self.floating = outer;
            return;
        }
        self.flush();
        if let Some(id) = self.tree.attr(i, "id").map(str::trim)
            && !id.is_empty()
            && self.all_ids < MAX_IDS
        {
            self.all_ids += 1;
            self.ids.push((cut(id, MAX_ID).to_string(), 0));
        }
        self.above = self.above.max(st.margin[0]);
        self.break_before |= st.break_before;
        self.left += st.margin[3] + st.padding[1];
        self.right += st.margin[1] + st.padding[0];
        let list = matches!(name, "ol" | "ul");
        if list {
            let start = (name == "ol")
                .then(|| self.tree.attr(i, "start"))
                .flatten()
                .and_then(number)
                .unwrap_or(1);
            self.lists.push(start - 1);
        }
        let table = name == "table" && self.table.len() < MAX_TABLE_DEPTH;
        if table {
            self.tables += 1;
            self.table.push(TableAt {
                number: self.tables,
                row: 0,
                col: 0,
                left: self.left,
                right: self.right,
                taken: [0; MAX_COLUMNS],
            });
        }
        let outer_cell = self.cell;
        let mut in_cell = false;
        if let Some(t) = self.table.last_mut() {
            if name == "tr" {
                t.row += 1;
                t.col = 0;
                for n in &mut t.taken {
                    *n = n.saturating_sub(1);
                }
            } else if matches!(name, "td" | "th") && self.cell.is_none_or(|c| c.table != t.number) {
                while t.col < MAX_COLUMNS && t.taken[t.col] > 0 {
                    t.col += 1;
                }
                let rows = self
                    .tree
                    .attr(i, "rowspan")
                    .and_then(|v| v.trim().parse::<u32>().ok())
                    .unwrap_or(1)
                    .clamp(1, MAX_ROWSPAN);
                let span = self
                    .tree
                    .attr(i, "colspan")
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(1)
                    .clamp(1, MAX_COLUMNS);
                if t.col + span <= MAX_COLUMNS {
                    for n in &mut t.taken[t.col..t.col + span] {
                        *n = rows;
                    }
                    self.cell = Some(Cell {
                        table: t.number,
                        row: t.row.max(1),
                        col: t.col as u16,
                        span: span as u16,
                        left: t.left,
                        right: t.right,
                    });
                    in_cell = true;
                }
                t.col += span;
            }
        }
        let outer = self.look.replace(Look {
            heading: heading(name),
            ..self.look_of(st)
        });
        let class = self.tree.attr(i, "class").unwrap_or("").trim();
        let outer_origin = std::mem::replace(&mut self.origin, format!("{name}.{class}"));
        let item = st.display == Display::ListItem;
        if item {
            let value = self.tree.attr(i, "value").and_then(number);
            let n = match self.lists.last_mut() {
                Some(n) => {
                    *n = value.unwrap_or(n.saturating_add(1));
                    *n
                }
                None => value.unwrap_or(1),
            };
            self.marker = marker(st.list_type, n).map(|m| (m, Run::of(st)));
        }
        self.children(i, depth);
        self.flush();
        if item {
            self.marker = None;
        }
        if in_cell {
            self.cell = outer_cell;
        }
        if table {
            self.table.pop();
        }
        self.look = outer;
        self.origin = outer_origin;
        if list {
            self.lists.pop();
        }
        self.left -= st.margin[3] + st.padding[1];
        self.right -= st.margin[1] + st.padding[0];
        self.above = self.above.max(st.margin[2]);
        self.break_before |= st.break_after;
    }

    /// An inline element `i`: its children in the text, a link kept with
    /// its bytes.
    fn inline(&mut self, i: usize, depth: usize) {
        let name = self.tree.elements[i].name.as_str();
        let href = (name == "a")
            .then(|| self.tree.attr(i, "href"))
            .flatten()
            .map(str::trim)
            .filter(|h| !h.is_empty() && self.all_links < MAX_LINKS);
        let Some(href) = href else {
            return self.children(i, depth);
        };
        let call = self.calls_note(i);
        let href = cut(href, MAX_ADDRESS).to_string();
        self.open_links
            .push((self.text.len(), self.blocks.len(), href, call));
        self.children(i, depth);
        if let Some((start, blocks, href, call)) = self.open_links.pop() {
            // A space owed before the link's first word is not its own.
            let start = if self.text[start..].starts_with(' ') {
                start + 1
            } else {
                start
            };
            if blocks == self.blocks.len() && start < self.text.len() {
                self.all_links += 1;
                self.links.push(Link {
                    range: start..self.text.len(),
                    href,
                    call,
                });
            }
        }
    }

    /// Whether the link `i` calls a note: its `epub:type` or class says so,
    /// or a superscript is around it or in it.
    fn calls_note(&self, i: usize) -> bool {
        let t = self.tree;
        let typed = t
            .attr(i, "type")
            .is_some_and(|v| v.split_whitespace().any(|v| v == "noteref"));
        let class = t.attr(i, "class").is_some_and(|c| {
            let c = c.to_ascii_lowercase();
            c.contains("noteref") || c.contains("footnote")
        });
        let mut around = false;
        let mut at = t.elements[i].parent;
        for _ in 0..MAX_DEPTH {
            let Some(p) = at else { break };
            if t.elements[p].name == "sup" {
                around = true;
                break;
            }
            at = t.elements[p].parent;
        }
        let inside = t.elements[i]
            .children
            .iter()
            .any(|c| matches!(c, Child::Element(e) if t.elements[*e].name == "sup"));
        typed || class || around || inside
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

    /// An image at `src`, in the style of element `i`, put in the text of
    /// the block being read; [`Builder::flush`] makes it a block of its own
    /// if it is alone there.
    fn image(&mut self, src: String, i: usize) {
        if self.images.len() >= MAX_INLINE_IMAGES {
            return;
        }
        let st = &self.styles[i];
        let float = match st.float {
            Float::None => self.floating,
            side => side,
        };
        let at = self.text.len();
        if float == Float::None {
            self.owed_space(st);
            let at = self.text.len();
            let mut object = [0; 4];
            self.push(OBJECT.encode_utf8(&mut object), st);
            if self.text.len() == at {
                return;
            }
        }
        let at = if float == Float::None {
            self.text.len() - OBJECT.len_utf8()
        } else {
            at
        };
        let image = Image {
            at,
            address: src,
            picture: None,
            width: st.width,
            height: st.height,
            float,
        };
        self.images.push((image, i));
    }

    /// The space owed before the next word or image, if there is one.
    fn owed_space(&mut self, st: &Style) {
        if self.space && !self.text.is_empty() && !self.text.ends_with(['\n', ' ']) {
            // The space between two words goes with the word before.
            let before = self.runs.last().map(|(_, r)| r.clone());
            match before {
                Some(run) => self.push_run(" ", run),
                None => self.push(" ", st),
            }
        }
        self.space = false;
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
        // The book's own U+FFFC would be taken for an image.
        let text = if text.contains(OBJECT) {
            text.replace(OBJECT, "").into()
        } else {
            text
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
            self.owed_space(st);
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

    /// Ends the block being read, if it has text or images.
    fn flush(&mut self) {
        self.space = false;
        let alone = self.text.chars().all(|c| matches!(c, OBJECT | ' ' | '\n'));
        if alone {
            self.text.clear();
            self.runs.clear();
            self.links.clear();
            return self.flush_images();
        }
        let trimmed = self.text.trim_end_matches([' ', '\n']).len();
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
        let images = std::mem::take(&mut self.images)
            .into_iter()
            .map(|(image, _)| Image {
                at: image.at.min(trimmed),
                ..image
            })
            .collect();
        let mut links = std::mem::take(&mut self.links);
        links.retain_mut(|l| {
            l.range.end = l.range.end.min(trimmed);
            l.range.start < l.range.end
        });
        let ids = std::mem::take(&mut self.ids)
            .into_iter()
            .map(|(id, at)| (id, at.min(trimmed)))
            .collect();
        // A link still open goes on in the next block from its start.
        for open in &mut self.open_links {
            open.0 = 0;
            open.1 = self.blocks.len() + 1;
        }
        self.blocks.push(Block {
            kind: Kind::Text,
            text,
            runs,
            look,
            images,
            links,
            ids,
            origin: self.origin.clone(),
            marker: self.marker.take(),
            cell: self.cell,
        });
    }

    /// The images of a block with no words, each a block of its own with the
    /// margins and breaks of its element.
    fn flush_images(&mut self) {
        for (image, i) in std::mem::take(&mut self.images) {
            let st = &self.styles[i];
            let mut look = self.look_of(st);
            look.above = self.above.max(st.margin[0]);
            look.break_before = std::mem::take(&mut self.break_before) || st.break_before;
            let ids = std::mem::take(&mut self.ids)
                .into_iter()
                .map(|(id, _)| (id, 0))
                .collect();
            self.blocks.push(Block {
                kind: Kind::Image,
                text: String::new(),
                runs: Vec::new(),
                look,
                images: vec![Image {
                    at: 0,
                    float: Float::None,
                    ..image
                }],
                links: Vec::new(),
                ids,
                origin: self.origin.clone(),
                marker: None,
                cell: self.cell,
            });
            self.above = st.margin[2];
            self.break_before = st.break_after;
        }
    }
}

/// The number of `start` or `value`, within a billion either way.
fn number(v: &str) -> Option<i64> {
    v.trim()
        .parse::<i64>()
        .ok()
        .map(|n| n.clamp(-1_000_000_000, 1_000_000_000))
}

/// The marker of item `n` of a list of `kind`: `None` for `none`. A number
/// a kind cannot write (no letter for 0, no Roman numeral past 3999) is
/// written in figures.
pub fn marker(kind: ListType, n: i64) -> Option<String> {
    const GREEK: &str = "αβγδεζηθικλμνξοπρστυφχψω";
    let letters = |alphabet: &[char]| -> Option<String> {
        if n < 1 {
            return None;
        }
        let base = alphabet.len() as i64;
        let mut out = Vec::new();
        let mut m = n;
        while m > 0 {
            m -= 1;
            out.push(alphabet[(m % base) as usize]);
            m /= base;
        }
        Some(out.into_iter().rev().collect())
    };
    let latin: Vec<char> = ('a'..='z').collect();
    let figures = format!("{n}.");
    let written = match kind {
        ListType::None => return None,
        ListType::Disc => return Some("\u{2022}".into()),
        ListType::Circle => return Some("\u{25e6}".into()),
        ListType::Square => return Some("\u{25aa}".into()),
        ListType::Decimal => None,
        ListType::DecimalZero => (0..10).contains(&n).then(|| format!("0{n}")),
        ListType::LowerAlpha => letters(&latin),
        ListType::UpperAlpha => letters(&latin).map(|s| s.to_uppercase()),
        ListType::LowerGreek => letters(&GREEK.chars().collect::<Vec<_>>()),
        ListType::LowerRoman => roman(n).map(|s| s.to_lowercase()),
        ListType::UpperRoman => roman(n),
    };
    Some(written.map_or(figures, |w| format!("{w}.")))
}

/// `n` in Roman numerals, from 1 to 3999.
fn roman(n: i64) -> Option<String> {
    if !(1..=3999).contains(&n) {
        return None;
    }
    let mut n = n;
    let mut out = String::new();
    for (value, digits) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= value {
            out.push_str(digits);
            n -= value;
        }
    }
    Some(out)
}

/// The paragraphs of `blocks` a conversion cut, joined (see
/// [`crate::viewer::joins`]): a text block that goes on in the next, of the
/// same element, class and look, with no break between them, takes it in
/// after a space, and the next loses its first-line indent. How many were.
pub fn join_cut(blocks: &mut Vec<Block>) -> usize {
    let mut joined = 0;
    let mut out: Vec<Block> = Vec::with_capacity(blocks.len());
    for b in std::mem::take(blocks) {
        let goes_on = out.last().is_some_and(|a| {
            a.kind == Kind::Text
                && b.kind == Kind::Text
                && b.marker.is_none()
                && a.cell == b.cell
                && a.origin == b.origin
                && !b.look.break_before
                && a.look.heading.is_none()
                && b.look.heading.is_none()
                && a.look.align == b.look.align
                && a.look.size == b.look.size
                && a.look.left == b.look.left
                && a.look.right == b.look.right
                && a.text.len() + 1 + b.text.len() <= MAX_BLOCK_TEXT
                && crate::viewer::joins::cut(
                    &a.text,
                    a.text.chars().count(),
                    &b.text,
                    b.text.chars().count(),
                )
        });
        let Some(a) = out.last_mut().filter(|_| goes_on) else {
            out.push(b);
            continue;
        };
        joined += 1;
        // The space goes with the last run before it.
        a.text.push(' ');
        if let Some((range, _)) = a.runs.last_mut() {
            range.end = a.text.len();
        }
        let shift = a.text.len();
        a.text.push_str(&b.text);
        for (range, run) in b.runs {
            let range = range.start + shift..range.end + shift;
            match a.runs.last_mut() {
                Some((r, last)) if *last == run && r.end == range.start => r.end = range.end,
                _ => a.runs.push((range, run)),
            }
        }
        a.images.extend(b.images.into_iter().map(|i| Image {
            at: i.at + shift,
            ..i
        }));
        a.links.extend(b.links.into_iter().map(|l| Link {
            range: l.range.start + shift..l.range.end + shift,
            ..l
        }));
        a.ids
            .extend(b.ids.into_iter().map(|(id, at)| (id, at + shift)));
    }
    *blocks = out;
    joined
}

/// A note of the book (an `aside` whose `epub:type` is a footnote, an
/// endnote or a note): not in the text, as in the book to read.
fn is_note(tree: &Tree, i: usize) -> bool {
    tree.elements[i].name == "aside"
        && tree.attr(i, "type").is_some_and(|t| {
            t.split_whitespace()
                .any(|t| matches!(t, "footnote" | "endnote" | "note" | "rearnote"))
        })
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
    fn an_image_alone_is_a_block_and_one_among_words_is_in_the_line() {
        let b = chapter_with(
            "<p>Before <img src=\"../Images/a.png\" alt=\"a\"/> after.</p>\
             <div class=\"fig\"> <img src=\"b.png\"/> </div>\
             <svg><image href=\"cover.jpg\"/></svg><img src=\"\"/><p>x\u{fffc}y</p>",
            ".fig { margin-top: 2em }",
        );
        let kinds: Vec<_> = b.iter().map(|b| (b.kind, b.text.as_str())).collect();
        assert_eq!(
            kinds,
            [
                (Kind::Text, "Before \u{fffc} after."),
                (Kind::Image, ""),
                (Kind::Image, ""),
                (Kind::Text, "xy"),
            ]
        );
        let addresses: Vec<_> = b
            .iter()
            .map(|b| {
                b.images
                    .iter()
                    .map(|i| (i.at, i.address.as_str()))
                    .collect::<Vec<_>>()
            })
            .collect();
        assert_eq!(
            addresses,
            [
                vec![(7, "../Images/a.png")],
                vec![(0, "b.png")],
                vec![(0, "cover.jpg")],
                vec![],
            ]
        );
        // The image alone has the room above of the block it is in.
        assert_eq!(b[1].look.above, 40.0);
        // The book finds its size; until then, none.
        assert!(
            b.iter()
                .flat_map(|b| &b.images)
                .all(|i| i.picture.is_none())
        );
    }

    #[test]
    fn an_image_takes_the_size_the_css_or_its_attributes_ask() {
        let b = chapter_with(
            "<p><img class=\"half\" src=\"a.png\"/></p><p><img width=\"300\" height=\"50%\" src=\"b.png\"/></p>\
             <p><img class=\"half\" width=\"10\" style=\"height: 2em\" src=\"c.png\"/></p>",
            ".half { width: 50%; height: auto }",
        );
        let sizes: Vec<_> = b
            .iter()
            .map(|b| (b.images[0].width, b.images[0].height))
            .collect();
        assert_eq!(
            sizes,
            [
                (Some(Extent::Share(0.5)), None),
                (Some(Extent::Px(375.0)), Some(Extent::Share(0.5))),
                (Some(Extent::Share(0.5)), Some(Extent::Px(40.0))),
            ]
        );
    }

    #[test]
    fn an_image_set_to_a_side_has_no_character_in_the_text() {
        let b = chapter_with(
            "<p><span class=\"drop\"><img src=\"w.png\"/></span>e begin.</p>\
             <p>Text <img style=\"float: right\" src=\"r.png\"/>here.</p>\
             <div class=\"drop\"><img src=\"alone.png\"/></div>",
            ".drop { float: left }",
        );
        let found: Vec<(&str, Vec<(usize, Float)>)> = b
            .iter()
            .map(|b| {
                (
                    b.text.as_str(),
                    b.images.iter().map(|i| (i.at, i.float)).collect(),
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("e begin.", vec![(0, Float::Left)]),
                ("Text here.", vec![(4, Float::Right)]),
                // With no words to go round, it is an image of its own.
                ("", vec![(0, Float::None)]),
            ]
        );
    }

    #[test]
    fn paragraphs_a_conversion_cut_are_joined_with_their_runs_and_links() {
        let long = "Dante disse que Ulisses, depois de tantas viagens e de tantos anos longe de \
                    casa e da mulher, partira de novo com os poucos companheiros que lhe \
                    restavam e afirmara ter viajado até";
        let mut b = chapter_with(
            &format!(
                "<p>{long}</p><p>o <em>Purgatório</em> (<a href=\"#x\">Inferno</a> XXVI).</p>\
                 <p>{long}</p><p class=\"c\">o fim, numa legenda.</p>\
                 <p>Nel mezzo del cammin di nostra vita</p><p>mi ritrovai per una selva oscura</p>"
            ),
            "",
        );
        assert_eq!(join_cut(&mut b), 1);
        let texts: Vec<&str> = b.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts.len(), 5, "{texts:?}");
        assert!(
            texts[0].ends_with("viajado até o Purgatório (Inferno XXVI)."),
            "{}",
            texts[0]
        );
        // The runs still cover the text, the italic and the link where they were.
        let mut at = 0;
        for (range, _) in &b[0].runs {
            assert_eq!(range.start, at);
            at = range.end;
        }
        assert_eq!(at, b[0].text.len());
        assert_eq!(looked(&b[0], |r| r.italic), ["Purgatório"]);
        assert_eq!(&b[0].text[b[0].links[0].range.clone()], "Inferno");
        assert!(texts[1].ends_with("até") && texts[2].starts_with("o fim"));
        assert_eq!(texts[4], "mi ritrovai per una selva oscura");
    }

    #[test]
    fn links_ids_and_notes_of_a_chapter() {
        let b = chapter_with(
            "<p id=\"top\">A call<a epub:type=\"noteref\" href=\"#fn1\">1</a>, \
             <sup><a href=\"notes.xhtml#n2\">2</a></sup> and <a class=\"x\" href=\"two.xhtml\">the \
             <em>next</em> chapter</a><span id=\"mid\">.</span></p>\
             <aside epub:type=\"footnote\" id=\"fn1\"><p>The note.</p></aside><p>After.</p>",
            "",
        );
        let texts: Vec<&str> = b.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, ["A call1, 2 and the next chapter.", "After."]);
        let links: Vec<(&str, &str, bool)> = b[0]
            .links
            .iter()
            .map(|l| (&b[0].text[l.range.clone()], l.href.as_str(), l.call))
            .collect();
        assert_eq!(
            links,
            [
                ("1", "#fn1", true),
                ("2", "notes.xhtml#n2", true),
                ("the next chapter", "two.xhtml", false),
            ]
        );
        let at = b[0].text.len() - 1;
        assert_eq!(b[0].ids, [("top".to_string(), 0), ("mid".to_string(), at)]);
        assert!(b[1].ids.is_empty() && b[1].links.is_empty());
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
        assert_eq!(texts, ["one", "two", "dot", "after\nbreak", "a  b\n c"]);
        let markers: Vec<Option<&str>> = b
            .iter()
            .map(|b| b.marker.as_ref().map(|(m, _)| m.as_str()))
            .collect();
        assert_eq!(
            markers,
            [Some("1."), Some("2."), Some("\u{2022}"), None, None]
        );
    }

    fn markers(body: &str, css: &str) -> Vec<String> {
        chapter_with(body, css)
            .iter()
            .filter_map(|b| b.marker.as_ref().map(|(m, _)| m.clone()))
            .collect()
    }

    #[test]
    fn a_list_counts_from_its_start_and_writes_its_markers_as_asked() {
        // start, value, and the count going on after a value.
        assert_eq!(
            markers(
                "<ol start=\"4\"><li>a</li><li value=\"10\">b</li><li>c</li></ol>",
                ""
            ),
            ["4.", "10.", "11."]
        );
        // The type attribute, under the book's sheet.
        assert_eq!(
            markers(
                "<ol type=\"a\"><li>a</li><li>b</li></ol><ol type=\"I\"><li>x</li></ol>\
                 <ol type=\"i\" class=\"d\"><li>y</li></ol>",
                ".d { list-style-type: decimal }"
            ),
            ["a.", "b.", "I.", "1."]
        );
        // Nested lists of dots go disc, circle, square; none has none; the
        // shorthand.
        assert_eq!(
            markers(
                "<ul><li>1<ul><li>2<ul><li>3</li></ul></li></ul></li></ul>\
                 <ul style=\"list-style: none\"><li>n</li></ul>\
                 <ul style=\"list-style: inside upper-roman\"><li>r</li></ul>",
                ""
            ),
            ["\u{2022}", "\u{25e6}", "\u{25aa}", "I."]
        );
        // Each kind, and the numbers it cannot write.
        use super::super::css::ListType as L;
        let m = |k, n| marker(k, n).unwrap();
        assert_eq!(m(L::LowerAlpha, 28), "ab.");
        assert_eq!(m(L::UpperAlpha, 0), "0.");
        assert_eq!(m(L::LowerRoman, 1994), "mcmxciv.");
        assert_eq!(m(L::UpperRoman, 4000), "4000.");
        assert_eq!(m(L::DecimalZero, 7), "07.");
        assert_eq!(m(L::LowerGreek, 25), "αα.");
        assert_eq!(m(L::Decimal, -3), "-3.");
        assert_eq!(marker(L::None, 1), None);
        // A huge start stays within its bounds.
        assert_eq!(
            markers("<ol start=\"99999999999999\"><li>a</li></ol>", ""),
            ["1000000000."]
        );
    }

    #[test]
    fn padding_moves_an_item_in_and_its_marker_is_not_joined_away() {
        let long = "an item that runs on and on without a stop at its end, ".repeat(3);
        let b = chapter_with(
            &format!("<ul class=\"p\"><li>{long}and</li><li>the next item</li></ul>"),
            ".p { margin-left: 0; padding-left: 2em }",
        );
        assert!(crate::viewer::joins::cut(&b[0].text, 200, &b[1].text, 13));
        assert!(b[0].look.left > 30.0, "{}", b[0].look.left);
        let mut joined = b.clone();
        assert_eq!(join_cut(&mut joined), 0);
    }

    #[test]
    fn the_cells_of_a_table_know_their_row_and_column() {
        let b = chapter_with(
            "<p>before</p><table><caption>cap</caption>\
             <thead><tr><th>a</th><th>b</th></tr></thead>\
             <tbody><tr><td colspan=\"2\">wide</td></tr>\
             <tr><td>x<table><tr><td>in</td><td>ner</td></tr></table>z</td><td><p>y1</p><p>y2</p></td></tr>\
             </tbody></table><p>after</p>",
            "",
        );
        type At = Option<(u32, u32, u16, u16)>;
        let cells: Vec<(&str, At)> = b
            .iter()
            .map(|b| {
                (
                    b.text.as_str(),
                    b.cell.map(|c| (c.table, c.row, c.col, c.span)),
                )
            })
            .collect();
        assert_eq!(
            cells,
            [
                ("before", None),
                ("cap", None),
                ("a", Some((1, 1, 0, 1))),
                ("b", Some((1, 1, 1, 1))),
                // A row of one cell is no row.
                ("wide", None),
                // A table in a cell is a table of its own.
                ("x", Some((1, 3, 0, 1))),
                ("in", Some((2, 1, 0, 1))),
                ("ner", Some((2, 1, 1, 1))),
                ("z", Some((1, 3, 0, 1))),
                ("y1", Some((1, 3, 1, 1))),
                ("y2", Some((1, 3, 1, 1))),
                ("after", None),
            ]
        );
        // A cell over two rows: the next row's cells come after it.
        let b = chapter_with(
            "<table><tr><td rowspan=\"2\">tall</td><td>a</td></tr><tr><td>b</td></tr>\
             <tr><td>c</td><td>d</td></tr></table>",
            "",
        );
        let at: Vec<(u32, u16)> = b
            .iter()
            .filter_map(|b| b.cell.map(|c| (c.row, c.col)))
            .collect();
        assert_eq!(at, [(1, 0), (1, 1), (2, 1), (3, 0), (3, 1)]);
        // Past the most columns, a cell is a paragraph.
        let wide = format!("<table><tr>{}</tr></table>", "<td>c</td>".repeat(70));
        let b = chapter_with(&wide, "");
        assert_eq!(b.iter().filter(|b| b.cell.is_some()).count(), MAX_COLUMNS);
        assert_eq!(b.len(), 70);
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
