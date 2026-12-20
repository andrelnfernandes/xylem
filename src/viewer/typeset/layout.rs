//! Blocks laid out by Parley into lines, and the lines into pages.
//!
//! Each block is set as its CSS says ([`super::css`], [`super::blocks`]):
//! its families, sizes, weights, slant, small capitals, lines under and
//! through, raised and lowered runs; its alignment, first-line indent,
//! height of line and margins. A page holds whole lines; a break the book
//! asks for starts a new page; a heading is not left alone at the foot of a
//! page, nor the first line of a paragraph.

use std::borrow::Cow;
use std::ops::Range;

use parley::{
    Alignment, AlignmentOptions, FloatedBox, FontFamily, FontFamilyName, FontFeatures, FontStyle,
    FontWeight, GenericFamily, IndentOptions, InlineBox, Layout, LineHeight, StyleProperty,
    VerticalAlign, YieldData,
};

use super::blocks::{Block, Image, Kind, OBJECT};
use super::css::{Align, Extent, Float, Raise};
use super::fonts::{Fonts, chosen_family};
use super::protocol::Font;

/// The most lines of a chapter laid out: past them, the rest is left.
pub const MAX_LINES: usize = 200_000;
/// The font sizes allowed, in pixels.
pub const MIN_SIZE: f32 = 6.0;
pub const MAX_SIZE: f32 = 200.0;

/// The page and the type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// The page, in pixels.
    pub width: f32,
    pub height: f32,
    /// The margin on each side, in pixels.
    pub margin: f32,
    /// The size of the text of a paragraph (`medium`), in pixels.
    pub size: f32,
    /// Paragraphs justified, unless the book says otherwise.
    pub justify: bool,
    /// The paragraphs a conversion cut joined (see [`crate::viewer::joins`]).
    pub join: bool,
    /// The font of the text: the book's, Noto Serif, or one the person
    /// chose.
    pub font: Font,
}

/// A block laid out, and where it stands in the column.
pub struct Laid {
    pub kind: Kind,
    pub layout: Layout<()>,
    /// Its left edge inside the text column, in pixels.
    pub left: f32,
    /// An image: its address in the book and the size it is shown at, in
    /// pixels of the page, centred in the block's width.
    pub picture: Option<(String, f32, f32)>,
    /// The addresses of the images in its lines, by the id of their box.
    pub images: Vec<String>,
    /// Its text, for the search (empty for an image or a rule).
    pub text: String,
    /// The images set to a side, the lines going round them: the id of each
    /// (its number among the images), and its place and size, from the
    /// block's left edge and the top of its first line.
    pub floats: Vec<Floated>,
    /// Its links, and the ids that start in it (see [`Block`]).
    pub links: Vec<super::blocks::Link>,
    pub ids: Vec<(String, usize)>,
    /// The width of the block, in pixels.
    pub width: f32,
    /// The marker of an item of a list, laid out, and where its layout's
    /// origin goes, from the block's left edge and the top of its first
    /// line: left of the line, its baseline on the line's.
    pub marker: Option<(Layout<()>, f32, f32)>,
    /// The hyphens drawn at the end of the lines the book broke at a soft
    /// hyphen: for each line, its number, its hyphen among `dashes`, and
    /// where that layout's origin goes, as for the marker.
    pub hyphens: Vec<(usize, usize, f32, f32)>,
    /// A hyphen laid out in each style that ends such a line.
    pub dashes: Vec<Layout<()>>,
}

/// An image set to a side in a block: its id, and its place and size.
#[derive(Debug, Clone, PartialEq)]
pub struct Floated {
    pub id: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Laid {
    /// How far below the top of its first line the block's images set to a
    /// side reach.
    pub fn floats_bottom(&self) -> f32 {
        self.floats
            .iter()
            .map(|f| f.y + f.height)
            .fold(0.0, f32::max)
    }
}

/// An image on a page: its block, and its place and size in the text
/// column, in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Pictured {
    pub block: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Lines `lines` of block `block` on a page, the top of the first at `y`
/// (from the top of the text column).
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub block: usize,
    pub lines: Range<usize>,
    pub y: f32,
}

/// What a page holds: runs of lines, and rules across the column at a height
/// (from its left to its right edge, in the column).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub placed: Vec<Placed>,
    pub rules: Vec<(f32, f32, f32)>,
    pub pictures: Vec<Pictured>,
}

/// A chapter laid out in pages.
pub struct Typeset {
    pub settings: Settings,
    pub laid: Vec<Laid>,
    pub pages: Vec<Page>,
    /// The lines were over [`MAX_LINES`]: the end of the chapter was left.
    /// Read by the tests; the report will tell it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub cut: bool,
}

impl Typeset {
    /// Where each page starts in the text of the chapter, from 0 to 1, by
    /// the bytes of the text before its first line: a place that does not
    /// change with the size of the page or of the type.
    pub fn starts(&self) -> Vec<f32> {
        let ends: Vec<usize> = self
            .laid
            .iter()
            .map(|l| match l.picture {
                // An image counts as a character: the pages it starts are
                // told apart.
                Some(_) => 1,
                None => l
                    .layout
                    .lines()
                    .last()
                    .map_or(0, |line| line.text_range().end),
            })
            .collect();
        let total: usize = ends.iter().sum();
        let mut before = vec![0usize; ends.len() + 1];
        for (i, end) in ends.iter().enumerate() {
            before[i + 1] = before[i] + end;
        }
        let mut last = 0.0;
        self.pages
            .iter()
            .map(|page| {
                let text = page.placed.first().map(|first| {
                    let within = self.laid.get(first.block).map_or(0, |l| {
                        l.layout
                            .lines()
                            .nth(first.lines.start)
                            .map_or(0, |line| line.text_range().start)
                    });
                    (
                        first.block,
                        before.get(first.block).copied().unwrap_or(total) + within,
                    )
                });
                // An image before the first line: the place of its block.
                let picture = page
                    .pictures
                    .first()
                    .map(|p| (p.block, before.get(p.block).copied().unwrap_or(total)));
                let Some((_, at)) = [text, picture]
                    .into_iter()
                    .flatten()
                    .min_by_key(|(b, _)| *b)
                else {
                    return last;
                };
                last = if total == 0 {
                    0.0
                } else {
                    (at as f64 / total as f64) as f32
                };
                last
            })
            .collect()
    }
}

impl Typeset {
    /// The page that holds byte `at` of block `block`: the one with its line,
    /// or its image; else the first page after it.
    pub fn page_of(&self, block: usize, at: usize) -> Option<usize> {
        let laid = self.laid.get(block)?;
        for (n, page) in self.pages.iter().enumerate() {
            if page.pictures.iter().any(|p| p.block == block) {
                return Some(n);
            }
            for p in page.placed.iter().filter(|p| p.block == block) {
                let last = laid
                    .layout
                    .lines()
                    .nth(p.lines.end.saturating_sub(1))
                    .map_or(0, |l| l.text_range().end);
                if at < last || p.lines.end >= laid.layout.len() {
                    return Some(n);
                }
            }
            if page.placed.iter().any(|p| p.block > block)
                || page.pictures.iter().any(|p| p.block > block)
            {
                return Some(n);
            }
        }
        self.pages.len().checked_sub(1)
    }
}

impl Settings {
    /// The width of the text column.
    pub fn column(&self) -> f32 {
        (self.width - 2.0 * self.margin).max(1.0)
    }

    /// The height of the text column.
    pub fn rows(&self) -> f32 {
        (self.height - 2.0 * self.margin).max(1.0)
    }

    /// What the CSS measures lengths against.
    pub fn base(&self) -> super::css::Base {
        super::css::Base {
            size: self.size.clamp(MIN_SIZE, MAX_SIZE),
            column: self.column(),
            justify: self.justify,
        }
    }
}

/// Lays out `blocks` in pages.
pub fn typeset(blocks: &[Block], fonts: &mut Fonts, settings: Settings) -> Typeset {
    let s = Settings {
        size: settings.size.clamp(MIN_SIZE, MAX_SIZE),
        margin: settings.margin.max(0.0),
        ..settings
    };
    let mut laid: Vec<Laid> = Vec::with_capacity(blocks.len());
    let mut lines = 0;
    let mut cut = false;
    let mut i = 0;
    while i < blocks.len() {
        if lines >= MAX_LINES {
            cut = true;
            break;
        }
        // The cells of a table, laid out together.
        if let Some(cell) = blocks[i].cell {
            let end = i + blocks[i..]
                .iter()
                .take_while(|b| b.cell.is_some_and(|c| c.table == cell.table))
                .count();
            for l in lay_table(&blocks[i..end], fonts, &s) {
                lines += l.layout.len().max(1);
                laid.push(l);
            }
            i = end;
            continue;
        }
        let block = &blocks[i];
        i += 1;
        // A block is never narrower than a fifth of the column, whatever its
        // margins.
        let column = s.column();
        let left = block.look.left.clamp(0.0, column * 0.8);
        let width = (column - left - block.look.right.max(0.0)).max(column * 0.2);
        let l = lay_one(block, fonts, left, width, &s);
        lines += l.layout.len().max(1);
        laid.push(l);
    }
    let pages = paginate(&blocks[..laid.len()], &laid, &s);
    Typeset {
        settings: s,
        laid,
        pages,
        cut,
    }
}

/// One block laid out `width` wide, `left` from the edge of the column.
fn lay_one(block: &Block, fonts: &mut Fonts, left: f32, width: f32, s: &Settings) -> Laid {
    if block.kind != Kind::Text {
        let picture = (block.kind == Kind::Image)
            .then(|| block.images.first())
            .flatten()
            .and_then(|image| {
                shown_size(image, s, width).map(|(w, h)| (image.address.clone(), w, h))
            });
        return Laid {
            kind: block.kind,
            layout: Layout::new(),
            left,
            picture,
            images: Vec::new(),
            text: String::new(),
            floats: Vec::new(),
            links: Vec::new(),
            ids: block.ids.clone(),
            width,
            marker: None,
            hyphens: Vec::new(),
            dashes: Vec::new(),
        };
    }
    let (layout, floats) = lay_block(block, fonts, width, s);
    let marker = block
        .marker
        .as_ref()
        .and_then(|(text, run)| lay_marker(text, run, &layout, block, fonts, s));
    let (hyphens, dashes) = lay_hyphens(block, &layout, fonts, s);
    Laid {
        kind: block.kind,
        layout,
        left,
        picture: None,
        images: block.images.iter().map(|i| i.address.clone()).collect(),
        text: block.text.clone(),
        floats,
        links: block.links.clone(),
        ids: block.ids.clone(),
        width,
        marker,
        hyphens,
        dashes,
    }
}

/// The room between two columns of a table, in ems.
const COLUMN_GAP: f32 = 0.75;

/// The blocks of the cells of one table, laid out: each column as wide as
/// its content asks (the narrowest it can be, its words one under the
/// other, up to the widest, its lines unbroken), shared out as a browser
/// does when the table is wider than the room; each cell laid out in the
/// width of its columns.
fn lay_table(blocks: &[Block], fonts: &mut Fonts, s: &Settings) -> Vec<Laid> {
    let Some(first) = blocks.first().and_then(|b| b.cell) else {
        return Vec::new();
    };
    let column = s.column();
    let left = first.left.clamp(0.0, column * 0.8);
    let room = (column - left - first.right.max(0.0)).max(column * 0.2);
    let gap = s.size * COLUMN_GAP;
    let cell = |b: &Block| b.cell.unwrap_or(first);
    let cols = blocks
        .iter()
        .map(|b| usize::from(cell(b).col) + usize::from(cell(b).span))
        .max()
        .unwrap_or(1)
        .clamp(1, super::blocks::MAX_COLUMNS);
    let inner = (room - gap * (cols - 1) as f32).max(cols as f32);
    // What each block asks: the narrowest and the widest.
    let asked: Vec<(f32, f32)> = blocks
        .iter()
        .map(|b| match b.kind {
            Kind::Text => {
                let (layout, _) = lay_block(b, fonts, inner, s);
                let w = layout.calculate_content_widths();
                (w.min.min(inner), w.max.min(inner))
            }
            Kind::Image => {
                let w = b
                    .images
                    .first()
                    .and_then(|i| shown_size(i, s, inner))
                    .map_or(0.0, |(w, _)| w);
                (w, w)
            }
            Kind::Rule => (0.0, 0.0),
        })
        .collect();
    let (mut min, mut max) = (vec![0.0f32; cols], vec![0.0f32; cols]);
    for (b, &(lo, hi)) in blocks.iter().zip(&asked) {
        let c = cell(b);
        if c.span == 1 {
            let k = usize::from(c.col).min(cols - 1);
            min[k] = min[k].max(lo);
            max[k] = max[k].max(hi);
        }
    }
    // A cell over several columns widens them evenly if they are too
    // narrow for it.
    for (b, &(lo, hi)) in blocks.iter().zip(&asked) {
        let c = cell(b);
        if c.span < 2 {
            continue;
        }
        let range = usize::from(c.col).min(cols - 1)..(usize::from(c.col + c.span)).min(cols);
        let between = gap * (range.len() - 1) as f32;
        for (widths, want) in [(&mut min, lo), (&mut max, hi)] {
            let have: f32 = widths[range.clone()].iter().sum::<f32>() + between;
            if want > have {
                let each = (want - have) / range.len() as f32;
                for w in &mut widths[range.clone()] {
                    *w += each;
                }
            }
        }
    }
    for k in 0..cols {
        max[k] = max[k].max(min[k]);
    }
    let (low, high): (f32, f32) = (min.iter().sum(), max.iter().sum());
    let widths: Vec<f32> = if high <= inner {
        max
    } else if low >= inner {
        min.iter().map(|w| w * inner / low.max(1.0)).collect()
    } else {
        let share = (inner - low) / (high - low).max(1e-3);
        min.iter()
            .zip(&max)
            .map(|(lo, hi)| lo + (hi - lo) * share)
            .collect()
    };
    let mut xs = Vec::with_capacity(cols);
    let mut x = left;
    for w in &widths {
        xs.push(x);
        x += w + gap;
    }
    blocks
        .iter()
        .map(|b| {
            let c = cell(b);
            let k = usize::from(c.col).min(cols - 1);
            let end = (k + usize::from(c.span)).min(cols);
            let width = (widths[k..end].iter().sum::<f32>() + gap * (end - k - 1) as f32).max(1.0);
            lay_one(b, fonts, xs[k], width, s)
        })
        .collect()
}

/// The size an image is shown at on the page, in a block `width` wide: a
/// pixel of it is a pixel of CSS (sixteen of them the size of the text),
/// unless the CSS asks for a width or a height (a share of the block's width,
/// or of the page's text height); it is fitted in what it asks, its
/// proportions kept, and never wider than `width` nor taller than the page's
/// text. `None` when it is not found, or of no size.
fn shown_size(image: &Image, s: &Settings, width: f32) -> Option<(f32, f32)> {
    let (w, h) = image.picture?;
    let (w, h) = (w as f32, h as f32);
    if w < 1.0 || h < 1.0 {
        return None;
    }
    let css = s.size / 16.0;
    let (w, h) = (w * css, h * css);
    let asked = |e: Option<Extent>, of: f32| {
        e.map(|e| match e {
            Extent::Px(px) => px,
            Extent::Share(share) => share * of,
        })
    };
    let fit = match (asked(image.width, width), asked(image.height, s.rows())) {
        (Some(aw), Some(ah)) => (aw / w).min(ah / h),
        (Some(aw), None) => aw / w,
        (None, Some(ah)) => ah / h,
        (None, None) => 1.0,
    };
    if !fit.is_finite() || fit <= 0.0 {
        return None;
    }
    let (w, h) = (w * fit, h * fit);
    let scale = (width / w).min(s.rows() / h).min(1.0);
    let (w, h) = (w * scale, h * scale);
    (w >= 0.5 && h >= 0.5).then_some((w.max(1.0), h.max(1.0)))
}

/// A CSS list of families, as Parley takes it, ending in Xylem's serif;
/// or, when the person chose another font than the book's, that one alone
/// (Noto Serif for what it has no glyph of).
fn families(names: &[String], font: Font) -> FontFamily<'static> {
    let mut list: Vec<FontFamilyName<'static>> = match font.family() {
        _ if font == Font::BOOK => names
            .iter()
            .map(|n| match GenericFamily::parse(n) {
                Some(g) => FontFamilyName::Generic(g),
                None => FontFamilyName::Named(Cow::Owned(n.clone())),
            })
            .collect(),
        Some(n) => vec![FontFamilyName::Named(Cow::Owned(chosen_family(n)))],
        None => Vec::new(),
    };
    list.push(FontFamilyName::Generic(GenericFamily::Serif));
    FontFamily::List(Cow::Owned(list))
}

/// The marker `text` of an item whose first block is laid out in `layout`:
/// set in `run`, its end a little left of the block's left edge (in the
/// margin of the list, or of the page), its baseline on that of the first
/// line.
fn lay_marker(
    text: &str,
    run: &super::blocks::Run,
    layout: &Layout<()>,
    block: &Block,
    fonts: &mut Fonts,
    s: &Settings,
) -> Option<(Layout<()>, f32, f32)> {
    let first = layout.lines().next()?.metrics().baseline;
    let marker = lay_alone(text, run, block, fonts, s);
    let line = marker.lines().next()?;
    let width = line.metrics().advance;
    let gap = run.size.clamp(MIN_SIZE, MAX_SIZE) * 0.5;
    let x = (-width - gap).max(-block.look.left.max(0.0) - s.margin);
    let y = first - line.metrics().baseline;
    (width > 0.0).then_some((marker, x, y))
}

/// `text` laid out on its own line in the style `run`, aligned to the start.
fn lay_alone(
    text: &str,
    run: &super::blocks::Run,
    block: &Block,
    fonts: &mut Fonts,
    s: &Settings,
) -> Layout<()> {
    let item = Block {
        kind: Kind::Text,
        text: text.to_string(),
        runs: vec![(0..text.len(), run.clone())],
        look: super::blocks::Look {
            align: Align::Start,
            indent: 0.0,
            ..block.look.clone()
        },
        images: Vec::new(),
        links: Vec::new(),
        ids: Vec::new(),
        origin: String::new(),
        marker: None,
        cell: None,
    };
    lay_block(&item, fonts, s.column(), s).0
}

/// The soft hyphen: a place the book allows a word to be broken, shown as
/// a hyphen only when the line is broken there.
pub const SOFT_HYPHEN: char = '\u{ad}';

/// The hyphens of the lines of `layout` that end at a soft hyphen of the
/// book (the last line excepted), each in the style of the text it ends:
/// see [`Laid::hyphens`]. Laid out once for each style.
#[allow(clippy::type_complexity)]
fn lay_hyphens(
    block: &Block,
    layout: &Layout<()>,
    fonts: &mut Fonts,
    s: &Settings,
) -> (Vec<(usize, usize, f32, f32)>, Vec<Layout<()>>) {
    let mut hyphens = Vec::new();
    let mut dashes: Vec<Layout<()>> = Vec::new();
    // The runs met, and their hyphen among `dashes`.
    let mut styles: Vec<(usize, usize)> = Vec::new();
    if !block.text.contains(SOFT_HYPHEN) {
        return (hyphens, dashes);
    }
    let last = layout.len().saturating_sub(1);
    for (i, line) in layout.lines().enumerate().take(last) {
        let end = line.text_range().end;
        if !block
            .text
            .get(..end)
            .is_some_and(|t| t.ends_with(SOFT_HYPHEN))
        {
            continue;
        }
        let at = end - SOFT_HYPHEN.len_utf8();
        let Some(run) = block.runs.iter().position(|(r, _)| r.contains(&at)) else {
            continue;
        };
        let dash = match styles.iter().find(|(r, _)| *r == run) {
            Some(&(_, d)) => d,
            None => {
                dashes.push(lay_alone("-", &block.runs[run].1, block, fonts, s));
                styles.push((run, dashes.len() - 1));
                dashes.len() - 1
            }
        };
        let Some(base) = dashes[dash].lines().next().map(|l| l.metrics().baseline) else {
            continue;
        };
        let x = ink_end(&line);
        if x.is_finite() {
            hyphens.push((i, dash, x, line.metrics().baseline - base));
        }
    }
    (hyphens, dashes)
}

/// One block laid out at `width`, and its images set to a side.
fn lay_block(
    block: &Block,
    fonts: &mut Fonts,
    width: f32,
    s: &Settings,
) -> (Layout<()>, Vec<Floated>) {
    let look = &block.look;
    let mut builder = fonts
        .layout
        .ranged_builder(&mut fonts.fonts, &block.text, 1.0, true);
    builder.push_default(StyleProperty::FontFamily(families(&[], s.font)));
    builder.push_default(StyleProperty::FontSize(look.size.clamp(MIN_SIZE, MAX_SIZE)));
    builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(
        look.line.clamp(1.0, MAX_SIZE * 5.0),
    )));
    for (range, run) in &block.runs {
        let range = range.clone();
        builder.push(
            StyleProperty::FontFamily(families(&run.family, s.font)),
            range.clone(),
        );
        builder.push(
            StyleProperty::FontSize(run.size.clamp(MIN_SIZE, MAX_SIZE)),
            range.clone(),
        );
        // Text larger than its block's takes lines as much higher, or the
        // lines of a title set in a `span` would run into each other.
        if run.size > look.size * 1.01 && look.size > 0.0 {
            builder.push(
                StyleProperty::LineHeight(LineHeight::Absolute(
                    (look.line * run.size / look.size).clamp(1.0, MAX_SIZE * 5.0),
                )),
                range.clone(),
            );
        }
        if run.weight != 400 {
            builder.push(
                StyleProperty::FontWeight(FontWeight::new(f32::from(run.weight))),
                range.clone(),
            );
        }
        if run.italic {
            builder.push(StyleProperty::FontStyle(FontStyle::Italic), range.clone());
        }
        if run.small_caps {
            builder.push(
                StyleProperty::FontFeatures(FontFeatures::from("\"smcp\" on")),
                range.clone(),
            );
        }
        match run.raise {
            Raise::Super => builder.push(
                StyleProperty::VerticalAlign(VerticalAlign::SUPER),
                range.clone(),
            ),
            Raise::Sub => builder.push(
                StyleProperty::VerticalAlign(VerticalAlign::SUB),
                range.clone(),
            ),
            Raise::Baseline => {}
        }
        if run.letter_spacing != 0.0 {
            builder.push(
                StyleProperty::LetterSpacing(run.letter_spacing),
                range.clone(),
            );
        }
        if run.underline {
            builder.push(StyleProperty::Underline(true), range.clone());
        }
        if run.strike {
            builder.push(StyleProperty::Strikethrough(true), range.clone());
        }
    }
    // Each image in a line is a box of its size, at the character that
    // stands for it; one not found is a box of no size.
    // An image set to a side is a floated box where it comes, the lines
    // broken round it below.
    let mut sides: Vec<(usize, Float, f32, f32)> = Vec::new();
    for (id, image) in block.images.iter().enumerate() {
        if image.float != Float::None {
            if let Some((w, h)) = shown_size(image, s, width * 0.8)
                && block.text.is_char_boundary(image.at.min(block.text.len()))
            {
                builder.push_floated_box(FloatedBox {
                    id: id as u64,
                    index: image.at.min(block.text.len()),
                });
                sides.push((id, image.float, w, h));
            }
            continue;
        }
        if !block
            .text
            .get(image.at..)
            .is_some_and(|t| t.starts_with(OBJECT))
        {
            continue;
        }
        let (w, h) = shown_size(image, s, width).unwrap_or((0.0, 0.0));
        builder.push_inline_box(InlineBox {
            id: id as u64,
            index: image.at,
            width: w,
            height: h,
            baseline: None,
            vertical_align: VerticalAlign::BASELINE,
        });
    }
    let mut layout = builder.build(&block.text);
    if look.indent != 0.0 {
        layout.set_text_indent(look.indent, IndentOptions::default());
    }
    let align = match look.align {
        Align::Start => Alignment::Start,
        Align::End => Alignment::End,
        Align::Left => Alignment::Left,
        Align::Right => Alignment::Right,
        Align::Center => Alignment::Center,
        Align::Justify => Alignment::Justify,
    };
    layout.set_alignment(align, AlignmentOptions::default());
    if sides.is_empty() {
        if block.text.contains(SOFT_HYPHEN) {
            break_hyphenated(&mut layout, width.max(1.0), block, fonts, s);
        } else {
            layout.break_all_lines(Some(width.max(1.0)));
        }
        return (layout, Vec::new());
    }
    let floats = break_round(&mut layout, width.max(1.0), &sides, look.size);
    (layout, floats)
}

/// Where the ink of `line` ends: its last glyphs, the spaces of a justified
/// line included; minus infinity for a line of nothing.
fn ink_end(line: &parley::Line<'_, ()>) -> f32 {
    line.items()
        .map(|item| match item {
            parley::PositionedLayoutItem::GlyphRun(r) => r.offset() + r.advance(),
            parley::PositionedLayoutItem::InlineBox(b) => b.x + b.width,
        })
        .fold(f32::NEG_INFINITY, f32::max)
}

/// The most times the lines of a block are broken again to make room for
/// the hyphens at its soft hyphens.
const HYPHEN_PASSES: usize = 4;

/// Breaks the lines of `layout`, `width` wide, keeping room for the hyphen
/// at the end of each line broken at a soft hyphen: such a line is broken
/// and aligned as much narrower as its hyphen is wide. A line made narrower
/// that then breaks at a space instead is aligned to the whole width. Each
/// line made narrower moves the lines below it, so the lines are broken
/// again, at most [`HYPHEN_PASSES`] times; a hyphen still past the edge
/// after that is drawn there.
fn break_hyphenated(
    layout: &mut Layout<()>,
    width: f32,
    block: &Block,
    fonts: &mut Fonts,
    s: &Settings,
) {
    // For each line: how much narrower it is broken, and whether it is
    // aligned to the whole width.
    let mut narrow: Vec<(f32, bool)> = Vec::new();
    // The width of the hyphen in each run met.
    let mut dashes: Vec<(usize, f32)> = Vec::new();
    for pass in 0..=HYPHEN_PASSES {
        let mut lines = layout.break_lines();
        let state = lines.state_mut();
        state.set_layout_max_advance(width);
        state.set_line_max_advance(width - narrow.first().map_or(0.0, |n| n.0));
        let mut i = 0usize;
        while lines.break_next().is_some() {
            if narrow.get(i).is_some_and(|n| n.1) {
                lines.set_prior_line_width(width);
            }
            i += 1;
            if i > MAX_LINES {
                break;
            }
            let less = narrow.get(i).map_or(0.0, |n| n.0);
            lines.state_mut().set_line_max_advance(width - less);
        }
        lines.finish();
        if pass == HYPHEN_PASSES {
            break;
        }
        let last = layout.len().saturating_sub(1);
        let mut want: Vec<(f32, bool)> = vec![(0.0, false); layout.len()];
        for (i, line) in layout.lines().enumerate().take(last) {
            let before = narrow.get(i).copied().unwrap_or((0.0, false));
            let end = line.text_range().end;
            if !block
                .text
                .get(..end)
                .is_some_and(|t| t.ends_with(SOFT_HYPHEN))
            {
                // Narrower before, now broken at a space: kept narrower (the
                // hyphen would come back at the whole width), aligned wide.
                if before.0 > 0.0 {
                    want[i] = (before.0, true);
                }
                continue;
            }
            if before.0 > 0.0 {
                want[i] = (before.0, false);
                continue;
            }
            let at = end - SOFT_HYPHEN.len_utf8();
            let Some(run) = block.runs.iter().position(|(r, _)| r.contains(&at)) else {
                continue;
            };
            let dash = match dashes.iter().find(|(r, _)| *r == run) {
                Some(&(_, w)) => w,
                None => {
                    let laid = lay_alone("-", &block.runs[run].1, block, fonts, s);
                    let w = laid.lines().next().map_or(0.0, |l| l.metrics().advance);
                    dashes.push((run, w));
                    w
                }
            };
            let ink = ink_end(&line).max(0.0);
            if ink + dash > width + 0.01 && dash > 0.0 && dash < width * 0.5 {
                want[i] = (dash, false);
            }
        }
        if want == narrow {
            break;
        }
        narrow = want;
    }
}

/// Breaks the lines of `layout`, `width` wide, round the images set to a
/// side `sides` (id, side, width, height): each goes at the top of the line
/// it comes in, at its side, past those already there; a line beside it is
/// as much narrower, and never narrower than a fifth of the width. A gap of
/// a quarter of the size of the text keeps the text off it.
fn break_round(
    layout: &mut Layout<()>,
    width: f32,
    sides: &[(usize, Float, f32, f32)],
    size: f32,
) -> Vec<Floated> {
    let gap = size * 0.25;
    let mut placed: Vec<(Float, Floated)> = Vec::new();
    let mut lines = layout.break_lines();
    let state = lines.state_mut();
    state.set_layout_max_advance(width);
    state.set_line_max_advance(width);
    // The room beside the images still reaching down to `y`.
    let room = |placed: &[(Float, Floated)], y: f32| {
        let reach = |side: Float| {
            placed
                .iter()
                .filter(|(s, f)| *s == side && f.y + f.height > y)
                .map(|(_, f)| f.width + gap)
                .sum::<f32>()
        };
        let (left, right) = (reach(Float::Left), reach(Float::Right));
        let left = left.min(width * 0.8);
        let right = right.min(width * 0.8 - left);
        (left, (width - left - right).max(width * 0.2))
    };
    let mut guard = 0usize;
    while let Some(event) = lines.break_next() {
        guard += 1;
        if guard > MAX_LINES {
            break;
        }
        let y = match event {
            YieldData::FloatedBox(data) => {
                let y = lines.committed_y() as f32;
                if let Some(&(id, side, w, h)) = sides.iter().find(|(id, ..)| *id as u64 == data.id)
                {
                    let (left, advance) = room(&placed, y);
                    let x = match side {
                        Float::Right => left + advance - w,
                        _ => left,
                    };
                    placed.push((
                        side,
                        Floated {
                            id,
                            x: x.max(0.0),
                            y,
                            width: w,
                            height: h,
                        },
                    ));
                }
                y
            }
            YieldData::LineBreak(data) => data.line_y_end as f32,
            YieldData::MaxHeightExceeded(_) => lines.committed_y() as f32,
        };
        let (left, advance) = room(&placed, y);
        let state = lines.state_mut();
        state.set_line_x(left);
        state.set_line_max_advance(advance);
    }
    lines.finish();
    placed.into_iter().map(|(_, f)| f).collect()
}

/// The lines of the blocks put on pages, top to bottom.
fn paginate(blocks: &[Block], laid: &[Laid], s: &Settings) -> Vec<Page> {
    let rows = s.rows();
    let mut p = Pager {
        pages: vec![Page::default()],
        y: 0.0,
        rows,
    };
    let mut b = 0;
    while b < laid.len() {
        // A row of a table: its cells side by side, on one page.
        if let Some(cell) = blocks[b].cell {
            let end = b + blocks[b..laid.len()]
                .iter()
                .take_while(|n| {
                    n.cell
                        .is_some_and(|c| c.table == cell.table && c.row == cell.row)
                })
                .count();
            p.row(blocks, laid, b..end, s);
            b = end;
            continue;
        }
        p.block(blocks, laid, b, s);
        b += 1;
    }
    let mut pages = p.pages;
    if pages.len() > 1 && Pager::empty(&pages) {
        pages.pop();
    }
    pages
}

/// The pages being filled, and how far down the last one is.
struct Pager {
    pages: Vec<Page>,
    y: f32,
    rows: f32,
}

impl Pager {
    fn empty(pages: &[Page]) -> bool {
        pages
            .last()
            .is_none_or(|p| p.placed.is_empty() && p.rules.is_empty() && p.pictures.is_empty())
    }

    fn new_page(&mut self) {
        self.pages.push(Page::default());
        self.y = 0.0;
    }

    /// The room above a block: none at the top of a page.
    fn gap(&self, above: f32) -> f32 {
        if Self::empty(&self.pages) {
            0.0
        } else {
            above.clamp(0.0, self.rows)
        }
    }

    /// The heights of the lines of a block of text.
    fn heights(block: &Laid) -> Vec<f32> {
        block
            .layout
            .lines()
            .map(|l| l.metrics().line_height)
            .collect()
    }

    /// Block `b` where the pages have got to.
    fn block(&mut self, blocks: &[Block], laid: &[Laid], b: usize, s: &Settings) {
        let rows = self.rows;
        let block = &laid[b];
        let look = &blocks[b].look;
        if look.break_before && !Self::empty(&self.pages) {
            self.new_page();
        }
        let gap = self.gap(look.above);
        if block.kind == Kind::Image {
            // An image not found or not read takes no room.
            let Some((_, w, h)) = &block.picture else {
                return;
            };
            if self.y + gap + h > rows && !Self::empty(&self.pages) {
                self.new_page();
            } else {
                self.y += gap;
            }
            let y = self.y;
            if let Some(page) = self.pages.last_mut() {
                page.pictures.push(Pictured {
                    block: b,
                    x: block.left + (block.width - w).max(0.0) / 2.0,
                    y,
                    width: *w,
                    height: *h,
                });
            }
            self.y += h;
            return;
        }
        if block.kind == Kind::Rule {
            if self.y + gap > rows {
                self.new_page();
            } else {
                self.y += gap;
            }
            let right = s.column() - look.right.max(0.0);
            let y = self.y;
            if let Some(page) = self.pages.last_mut() {
                page.rules
                    .push((y, block.left, right.max(block.left + 1.0)));
            }
            return;
        }
        let heights = Self::heights(block);
        if heights.is_empty() {
            return;
        }
        // A heading keeps two lines of what follows with it; a paragraph does
        // not leave its first line alone at the foot of the page.
        let next = blocks.get(b + 1).map_or(0.0, |n| 2.0 * n.look.line);
        let keep = if look.heading.is_some() {
            heights.iter().sum::<f32>() + next
        } else {
            heights[0] + heights.get(1).copied().unwrap_or(0.0)
        };
        // An image set to a side is not cut by the foot of the page.
        let keep = keep.max(block.floats_bottom());
        if self.y + gap + keep.min(rows) > rows && !Self::empty(&self.pages) {
            self.new_page();
        } else {
            self.y += gap;
        }
        let mut first = 0;
        let mut top = self.y;
        let start = self.y;
        for (i, h) in heights.iter().enumerate() {
            if self.y + h > rows && i > first {
                if let Some(page) = self.pages.last_mut() {
                    page.placed.push(Placed {
                        block: b,
                        lines: first..i,
                        y: top,
                    });
                }
                self.new_page();
                first = i;
                top = 0.0;
            }
            self.y += h;
        }
        if let Some(page) = self.pages.last_mut() {
            page.placed.push(Placed {
                block: b,
                lines: first..heights.len(),
                y: top,
            });
        }
        // An image set to a side taller than the block's lines: what follows
        // comes under it.
        if first == 0 {
            self.y = self
                .y
                .max(start + block.floats_bottom())
                .min(rows.max(self.y));
        }
    }

    /// The blocks `range` of one row of a table: each cell's blocks one
    /// under the other, the cells side by side, the row as tall as its
    /// tallest cell and never cut by the foot of a page. A row taller than
    /// a page is laid out as paragraphs, one cell under the other.
    fn row(&mut self, blocks: &[Block], laid: &[Laid], range: Range<usize>, s: &Settings) {
        let rows = self.rows;
        let starts_table = range.start == 0
            || blocks[range.start - 1]
                .cell
                .is_none_or(|c| c.table != blocks[range.start].cell.map_or(0, |c| c.table));
        // Where each block goes in its cell, and the height of the row.
        let mut places: Vec<f32> = Vec::with_capacity(range.len());
        let mut bottoms: Vec<(u16, f32)> = Vec::new();
        for b in range.clone() {
            let col = blocks[b].cell.map_or(0, |c| c.col);
            let height = match laid[b].kind {
                Kind::Image => laid[b].picture.as_ref().map_or(0.0, |(_, _, h)| *h),
                Kind::Rule => 0.0,
                Kind::Text => Self::heights(&laid[b]).iter().sum(),
            };
            let at = match bottoms.iter_mut().find(|(c, _)| *c == col) {
                Some((_, bottom)) => {
                    let at = *bottom + blocks[b].look.above.clamp(0.0, rows);
                    *bottom = at + height;
                    at
                }
                None => {
                    bottoms.push((col, height));
                    0.0
                }
            };
            places.push(at);
        }
        let height = bottoms.iter().map(|(_, h)| *h).fold(0.0, f32::max);
        if height > rows {
            for b in range {
                self.block(blocks, laid, b, s);
            }
            return;
        }
        let above = if starts_table {
            range
                .clone()
                .map(|b| blocks[b].look.above)
                .fold(0.0, f32::max)
        } else {
            s.size * 0.4
        };
        let breaks = starts_table && range.clone().any(|b| blocks[b].look.break_before);
        if breaks && !Self::empty(&self.pages) {
            self.new_page();
        }
        let gap = self.gap(above);
        if self.y + gap + height > rows && !Self::empty(&self.pages) {
            self.new_page();
        } else {
            self.y += gap;
        }
        let top = self.y;
        for (b, at) in range.zip(places) {
            let block = &laid[b];
            let y = top + at;
            let Some(page) = self.pages.last_mut() else {
                break;
            };
            match block.kind {
                Kind::Image => {
                    if let Some((_, w, h)) = &block.picture {
                        page.pictures.push(Pictured {
                            block: b,
                            x: block.left + (block.width - w).max(0.0) / 2.0,
                            y,
                            width: *w,
                            height: *h,
                        });
                    }
                }
                Kind::Rule => {}
                Kind::Text => {
                    let n = block.layout.len();
                    if n > 0 {
                        page.placed.push(Placed {
                            block: b,
                            lines: 0..n,
                            y,
                        });
                    }
                }
            }
        }
        self.y = top + height;
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::blocks::tests::chapter_with;
    use super::*;

    pub fn settings() -> Settings {
        Settings {
            width: 600.0,
            height: 800.0,
            margin: 40.0,
            size: 20.0,
            justify: true,
            join: true,
            font: Default::default(),
        }
    }

    pub fn chapter(paragraphs: usize) -> Vec<Block> {
        let p = "<p>Lorem ipsum dolor sit amet, <em>consectetur adipiscing</em> elit, sed do \
                 eiusmod tempor incididunt ut labore et <b>dolore magna</b> aliqua. Ut enim \
                 ad minim veniam, quis nostrud exercitation ullamco laboris.</p>";
        chapter_with(&format!("<h1>Chapter One</h1>{}", p.repeat(paragraphs)), "")
    }

    /// A chapter with images of `sizes` among its paragraphs, found.
    fn pictured(sizes: &[(u32, u32)]) -> Vec<Block> {
        let mut body = String::from("<p>Words before the images.</p>");
        for (n, _) in sizes.iter().enumerate() {
            body.push_str(&format!("<img src=\"{n}.png\"/><p>After image {n}.</p>"));
        }
        let mut blocks = chapter_with(&body, "");
        let mut found = sizes.iter();
        for b in &mut blocks {
            if b.kind == Kind::Image {
                b.images[0].picture = found.next().copied();
            }
        }
        blocks
    }

    #[test]
    fn an_image_is_shown_as_large_as_its_pixels_within_the_column_and_page() {
        let mut fonts = Fonts::new();
        let s = settings();
        // 400 x 300 pixels at a type of 20 (a pixel of CSS is 1.25): 500 x 375,
        // centred in the column of 520.
        let t = typeset(&pictured(&[(400, 300)]), &mut fonts, s);
        let p = &t.pages[0].pictures[0];
        assert_eq!((p.width, p.height), (500.0, 375.0));
        assert_eq!(p.x, 10.0);
        // As wide as the column, and as tall as the page: made smaller, its
        // proportions kept.
        let t = typeset(&pictured(&[(2000, 1000), (500, 4000)]), &mut fonts, s);
        let all: Vec<&Pictured> = t.pages.iter().flat_map(|p| &p.pictures).collect();
        assert_eq!((all[0].width, all[0].height), (520.0, 260.0));
        assert!((all[1].height - s.rows()).abs() < 0.01);
        assert!((all[1].width - s.rows() / 8.0).abs() < 0.01);
        // The tall one did not fit under the first: a page of its own, which
        // starts after the place of the page before it.
        let page = t
            .pages
            .iter()
            .position(|p| {
                p.pictures
                    .iter()
                    .any(|q| (q.height - s.rows()).abs() < 0.01)
            })
            .unwrap();
        assert!(page > 0);
        let starts = t.starts();
        assert!(starts[page] > starts[page - 1], "{starts:?}");
    }

    #[test]
    fn the_text_is_set_in_the_font_chosen_and_the_book_keeps_its_own() {
        use super::super::fonts::tests::BOLD;
        let mut fonts = Fonts::new();
        assert!(fonts.register_face(BOLD, "book face", 400, false));
        // Bold, wider than the regular: the book's own, then the person's.
        assert!(fonts.register_chosen(BOLD, 2));
        assert!(!fonts.register_chosen(b"not a font", 3));
        let blocks = chapter_with(
            "<p class=\"own\">Words of a book.</p><div>Words of a book.</div>",
            ".own { font-family: \"book face\", serif }",
        );
        let wide = |fonts: &mut Fonts, font: Font| {
            let s = Settings {
                justify: false,
                font,
                ..settings()
            };
            let t = typeset(&blocks, fonts, s);
            (t.laid[0].layout.width(), t.laid[1].layout.width())
        };
        let (own, plain) = wide(&mut fonts, Font::BOOK);
        assert!(own > plain * 1.05, "{own} {plain}");
        let serif = wide(&mut fonts, Font::SERIF);
        assert_eq!(serif, (plain, plain));
        let chosen = wide(&mut fonts, Font::chosen(2));
        assert_eq!(chosen, (own, own));
        // A family chosen but not read: Noto Serif.
        assert_eq!(wide(&mut fonts, Font::chosen(3)), (plain, plain));
    }

    #[test]
    fn the_marker_of_an_item_hangs_left_of_its_first_line_on_its_baseline() {
        let mut fonts = Fonts::new();
        let s = settings();
        let blocks = chapter_with(
            "<ol><li>First item.</li><li><p>Second, in a paragraph.</p><p>More.</p></li></ol>",
            "",
        );
        let t = typeset(&blocks, &mut fonts, s);
        for (b, laid) in t.laid.iter().enumerate().take(2) {
            let (marker, x, y) = laid.marker.as_ref().expect("a marker");
            let line = marker.lines().next().unwrap().metrics();
            // Its end left of the text, half an em away.
            assert!((x + line.advance + s.size * 0.5).abs() < 0.01, "{b}");
            let first = laid.layout.lines().next().unwrap().metrics().baseline;
            assert!((y + line.baseline - first).abs() < 0.01, "{b}");
        }
        // The item's second paragraph has none; the page shows the markers.
        assert!(t.laid[2].marker.is_none());
        let page = super::super::draw::page(&t, 0).unwrap();
        let left = (s.margin + t.laid[0].left) as u32;
        let first = &t.laid[0].layout.lines().next().unwrap().metrics();
        let dark = (0..first.line_height as u32).any(|dy| {
            let y = s.margin as u32 + dy;
            (left.saturating_sub(30)..left)
                .any(|x| page.rgba[((y * page.width + x) * 4) as usize] < 128)
        });
        assert!(dark, "the marker is drawn");
    }

    #[test]
    fn a_line_broken_at_a_soft_hyphen_ends_with_a_hyphen_and_the_word_stays_whole() {
        let mut fonts = Fonts::new();
        let s = settings();
        let words = "extra&shy;ordi&shy;nary ".repeat(60);
        let blocks = chapter_with(&format!("<p>{words}</p><p>extra&shy;ordinary</p>"), "");
        let t = typeset(&blocks, &mut fonts, s);
        let laid = &t.laid[0];
        assert!(!laid.hyphens.is_empty(), "some lines break inside a word");
        assert_eq!(laid.dashes.len(), 1, "one style, one hyphen laid out");
        let lines: Vec<_> = laid.layout.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let end = line.text_range().end;
            let soft = laid.text[..end].ends_with(SOFT_HYPHEN);
            let hyphen = laid.hyphens.iter().find(|h| h.0 == i);
            assert_eq!(soft, hyphen.is_some(), "line {i}");
            if let Some(&(_, _, x, y)) = hyphen {
                // Right after the line's last glyphs, on its baseline.
                let m = line.metrics();
                assert!(x > m.offset + m.advance * 0.5 && x <= s.column() + 0.01);
                // Room was kept for it: it ends inside the column.
                let dash = laid.dashes[0].lines().next().unwrap().metrics().advance;
                assert!(x + dash <= s.column() + 0.5, "line {i}: {x} + {dash}");
                let base = laid.dashes[0].lines().next().unwrap().metrics().baseline;
                assert!((y + base - m.baseline).abs() < 0.01);
            }
        }
        // A soft hyphen at the end of a block's last line is not drawn.
        assert!(t.laid[1].hyphens.is_empty());
        // The text of the page has the words whole, without soft hyphens.
        let text = super::super::draw::page_text(&t, 0).unwrap();
        assert_eq!(text.text.chars().count(), text.boxes.len());
        assert!(!text.text.contains(SOFT_HYPHEN));
        for word in text.text.split_whitespace() {
            assert!(
                word == "extraordinary" || word == "Chapter" || word == "One",
                "{word:?}"
            );
        }
        // The hyphen is drawn: ink right of the first line broken in a word.
        let (i, _, x, _) = laid.hyphens[0];
        let page = super::super::draw::page(&t, 0).unwrap();
        let m = lines[i].metrics();
        let top = s.margin + t.pages[0].placed[0].y - lines[0].metrics().block_min_coord;
        let x0 = (s.margin + laid.left + x) as u32;
        let dark = (m.block_min_coord as u32..m.block_max_coord as u32).any(|dy| {
            let y = (top as u32) + dy;
            (x0..x0 + (s.size / 3.0) as u32)
                .any(|x| page.rgba[((y * page.width + x) * 4) as usize] < 128)
        });
        assert!(dark, "the hyphen is drawn");
    }

    #[test]
    fn the_columns_of_a_table_are_as_wide_as_their_content_and_a_row_is_never_cut() {
        let mut fonts = Fonts::new();
        let s = settings();
        // Short cells: the table as narrow as its words, the cells of a row
        // side by side at one height.
        let blocks = chapter_with(
            "<table><tr><td>One</td><td>Two</td></tr><tr><td>Three</td><td>4</td></tr></table>",
            "",
        );
        let t = typeset(&blocks, &mut fonts, s);
        let width = |b: usize| t.laid[b].layout.calculate_content_widths().max;
        let gap = s.size * COLUMN_GAP;
        assert_eq!(t.laid[0].left, 0.0);
        assert!((t.laid[1].left - (width(2).max(width(0)) + gap)).abs() < 0.01);
        assert_eq!(t.laid[1].left, t.laid[3].left, "a column");
        let ys: Vec<f32> = t.pages[0].placed.iter().map(|p| p.y).collect();
        assert_eq!(ys[0], ys[1]);
        assert_eq!(ys[2], ys[3]);
        assert!(ys[2] > ys[0]);
        // A long cell beside a short one: the long one takes the room left,
        // its lines broken, and the row is as tall as it.
        let long = "word ".repeat(80);
        let blocks = chapter_with(
            &format!("<table><tr><td>Name</td><td>{long}</td></tr></table><p>Under.</p>"),
            "",
        );
        let t = typeset(&blocks, &mut fonts, s);
        let column = s.column();
        assert!(t.laid[0].width < column / 4.0);
        assert!((t.laid[1].left + t.laid[1].width - column).abs() < 0.5);
        let tall: f32 = t.laid[1].layout.height();
        let under = t.pages[0].placed.iter().find(|p| p.block == 2).unwrap();
        assert!(under.y >= tall, "{} {tall}", under.y);
        // Many rows: each on one page, whole.
        let row = "<tr><td>Left cell</td><td>a cell with words that take two lines or more \
                   when the column is narrow</td></tr>";
        let blocks = chapter_with(&format!("<table>{}</table>", row.repeat(60)), "");
        let t = typeset(&blocks, &mut fonts, s);
        assert!(t.pages.len() > 2);
        for (b, l) in t.laid.iter().enumerate() {
            let on: Vec<&Placed> = t
                .pages
                .iter()
                .flat_map(|p| &p.placed)
                .filter(|p| p.block == b)
                .collect();
            assert_eq!(on.len(), 1, "block {b} cut");
            assert_eq!(on[0].lines, 0..l.layout.len());
        }
        for page in &t.pages {
            for pair in page.placed.chunks(2) {
                assert_eq!(pair[0].y, pair[1].y, "a row on two pages");
            }
        }
    }

    /// The boxes of the images in the lines of `t`: their id, line, size.
    fn boxes(t: &Typeset, block: usize) -> Vec<(u64, usize, f32, f32)> {
        let mut out = Vec::new();
        for (n, line) in t.laid[block].layout.lines().enumerate() {
            for item in line.items() {
                if let parley::PositionedLayoutItem::InlineBox(b) = item {
                    out.push((b.id, n, b.width, b.height));
                }
            }
        }
        out
    }

    #[test]
    fn an_image_among_words_is_set_in_the_line_as_tall_as_it_is() {
        let mut fonts = Fonts::new();
        let s = settings();
        let mut blocks = chapter_with(
            "<p>An icon <img src=\"i.png\"/> in a line, and <img src=\"gone.png\"/> one not found.</p>",
            "",
        );
        blocks[0].images[0].picture = Some((16, 48));
        let t = typeset(&blocks, &mut fonts, s);
        assert_eq!(t.laid[0].images, ["i.png", "gone.png"]);
        // 16 x 48 pixels of CSS at a type of 20: 20 x 60; the one not found
        // has no size.
        assert_eq!(boxes(&t, 0), [(0, 0, 20.0, 60.0), (1, 0, 0.0, 0.0)]);
        let line = t.laid[0]
            .layout
            .lines()
            .next()
            .unwrap()
            .metrics()
            .line_height;
        assert!(line >= 60.0, "{line}");
    }

    #[test]
    fn an_image_is_fitted_in_the_size_the_css_asks() {
        let mut fonts = Fonts::new();
        let s = settings();
        let mut blocks = chapter_with(
            "<div><img style=\"width: 50%\" src=\"a.png\"/></div>\
             <div><img style=\"height: 100%\" src=\"b.png\"/></div>\
             <div><img width=\"100\" height=\"100\" src=\"c.png\"/></div>\
             <div><img style=\"width: 300%\" src=\"d.png\"/></div>\
             <p>A word <img style=\"height: 1em\" src=\"e.png\"/>.</p>",
            "",
        );
        for b in &mut blocks {
            for i in &mut b.images {
                i.picture = Some((40, 20));
            }
        }
        let t = typeset(&blocks, &mut fonts, s);
        let all: Vec<(f32, f32)> = t
            .pages
            .iter()
            .flat_map(|p| &p.pictures)
            .map(|p| (p.width, p.height))
            .collect();
        let near =
            |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        // Half the column; the page's height, but no wider than the column;
        // fitted in 125 x 125 (100 pixels of CSS); the column at most.
        assert!(near(all[0], (260.0, 130.0)), "{all:?}");
        assert!(near(all[1], (520.0, 260.0)), "{all:?}");
        assert!(near(all[2], (125.0, 62.5)), "{all:?}");
        assert!(near(all[3], (520.0, 260.0)), "{all:?}");
        // In a line, as tall as the text.
        let b = boxes(&t, 4);
        assert!(near((b[0].2, b[0].3), (40.0, 20.0)), "{b:?}");
    }

    #[test]
    fn the_lines_go_round_an_image_set_to_a_side() {
        let mut fonts = Fonts::new();
        let s = settings();
        let p = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod \
                 tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, \
                 quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo.";
        let mut blocks = chapter_with(
            &format!(
                "<p><span style=\"float: left\"><img src=\"w.png\"/></span>{p}</p>\
                 <p><img style=\"float: right\" src=\"r.png\"/>{p}</p>"
            ),
            "",
        );
        for b in &mut blocks {
            for i in &mut b.images {
                i.picture = Some((64, 64));
            }
        }
        assert_eq!(
            blocks[0].text,
            p.split_whitespace().collect::<Vec<_>>().join(" ")
        );
        let t = typeset(&blocks, &mut fonts, s);
        let column = s.column();
        // 64 pixels of CSS at a type of 20: 80 x 80, at the left of the first
        // line; the lines beside it start past it, and end at the column's
        // edge; those below it start at the edge.
        let f = &t.laid[0].floats;
        assert_eq!(f.len(), 1);
        assert_eq!(
            (f[0].x, f[0].y, f[0].width, f[0].height),
            (0.0, 0.0, 80.0, 80.0)
        );
        let lines: Vec<_> = t.laid[0].layout.lines().collect();
        assert!(lines.len() > 4, "{}", lines.len());
        let mut beside = 0;
        for line in &lines[..lines.len() - 1] {
            let m = line.metrics();
            let left = m.inline_min_coord + m.offset;
            // The space that hangs past the end is not ink.
            let right = left + m.advance + extra(line) - m.hanging_advance;
            if m.block_min_coord < 80.0 {
                beside += 1;
                assert!(left >= 80.0, "{m:?}");
            } else {
                assert!(left < 1.0, "{m:?}");
            }
            assert!(
                right > column - 6.0 && right < column + 1.0,
                "{m:?} {column}"
            );
        }
        assert!(beside >= 2, "{beside}");
        // On the right: the lines beside it end before it.
        let f = &t.laid[1].floats;
        assert!((f[0].x + f[0].width - column).abs() < 0.01, "{f:?}");
        let first = *t.laid[1].layout.lines().next().unwrap().metrics();
        assert!(first.inline_min_coord.abs() < 1.0, "{first:?}");
        assert!(first.inline_max_coord <= column - 80.0 + 1.0, "{first:?}");
    }

    #[test]
    fn what_follows_an_image_set_to_a_side_comes_under_it() {
        let mut fonts = Fonts::new();
        let s = settings();
        let mut blocks = chapter_with(
            "<p><img style=\"float: left\" src=\"w.png\"/>Short.</p><p>Next.</p>",
            "",
        );
        blocks[0].images[0].picture = Some((64, 160));
        let t = typeset(&blocks, &mut fonts, s);
        // 80 x 200 beside one line: the next paragraph starts under it.
        assert_eq!(t.laid[0].floats_bottom(), 200.0);
        let next = &t.pages[0].placed[1];
        assert_eq!(next.block, 1);
        assert!(next.y >= 200.0, "{next:?}");
    }

    #[test]
    fn an_image_not_found_takes_no_room() {
        let mut fonts = Fonts::new();
        let mut blocks = pictured(&[(400, 300)]);
        for b in &mut blocks {
            for i in &mut b.images {
                i.picture = None;
            }
        }
        let t = typeset(&blocks, &mut fonts, settings());
        assert!(t.pages.iter().all(|p| p.pictures.is_empty()));
        assert_eq!(t.pages.len(), 1);
    }

    #[test]
    fn a_chapter_fills_pages_whole_lines_at_a_time() {
        let mut fonts = Fonts::new();
        let s = settings();
        let t = typeset(&chapter(40), &mut fonts, s);
        assert!(t.pages.len() > 2, "{} pages", t.pages.len());
        assert!(!t.cut);
        let mut seen = vec![0usize; t.laid.len()];
        for page in &t.pages {
            let mut bottom = 0.0f32;
            for p in &page.placed {
                assert_eq!(p.lines.start, seen[p.block], "{p:?}");
                seen[p.block] = p.lines.end;
                let h: f32 = t.laid[p.block]
                    .layout
                    .lines()
                    .skip(p.lines.start)
                    .take(p.lines.len())
                    .map(|l| l.metrics().line_height)
                    .sum();
                bottom = bottom.max(p.y + h);
            }
            assert!(bottom <= s.rows() + 0.01, "{bottom} over {}", s.rows());
        }
        for (b, laid) in t.laid.iter().enumerate() {
            assert_eq!(seen[b], laid.layout.len(), "block {b}");
        }
    }

    #[test]
    fn justified_lines_reach_the_edge_and_the_bold_is_another_font() {
        let mut fonts = Fonts::new();
        let s = settings();
        let t = typeset(&chapter(3), &mut fonts, s);
        let p = &t.laid[2];
        let lines: Vec<_> = p.layout.lines().collect();
        assert!(lines.len() > 2);
        for line in &lines[1..lines.len() - 1] {
            let m = line.metrics();
            // The space that hangs past the end is not ink.
            let right = m.offset + m.advance + extra(line) - m.hanging_advance;
            assert!(
                (right - s.column()).abs() < 1.0,
                "{right} against {}",
                s.column()
            );
        }
        let h = t.laid[0]
            .layout
            .lines()
            .next()
            .unwrap()
            .metrics()
            .line_height;
        assert!(h > lines[0].metrics().line_height);
        let mut fonts_seen = std::collections::HashSet::new();
        for line in &lines {
            for item in line.items() {
                if let parley::PositionedLayoutItem::GlyphRun(run) = item {
                    fonts_seen.insert(run.run().font().data.id());
                }
            }
        }
        assert!(
            fonts_seen.len() >= 3,
            "regular, italic and bold: {fonts_seen:?}"
        );
    }

    #[test]
    fn the_books_breaks_and_margins_place_the_blocks() {
        let mut fonts = Fonts::new();
        let s = settings();
        let blocks = chapter_with(
            "<p>One.</p><h2 style=\"page-break-before: always\">Two</h2>\
             <p class=\"r\">Right.</p><p class=\"in\">In.</p>",
            ".r { text-align: right } .in { margin-left: 100px; margin-top: 3em }",
        );
        let t = typeset(&blocks, &mut fonts, s);
        assert_eq!(t.pages.len(), 2, "the heading starts a page");
        assert_eq!(t.pages[1].placed[0].block, 1);
        assert_eq!(t.pages[1].placed[0].y, 0.0, "no room at the top of a page");
        // Right aligned: the line ends at the column's edge.
        let r = t.laid[2].layout.lines().next().unwrap();
        let m = r.metrics();
        assert!((m.offset + m.advance - s.column()).abs() < 1.0, "{m:?}");
        // Set in by its margin (100 CSS pixels), with room above.
        assert_eq!(t.laid[3].left, 125.0);
        let (y2, y3) = (t.pages[1].placed[1].y, t.pages[1].placed[2].y);
        assert!(y3 - y2 > 60.0, "{y2} {y3}");
    }

    /// The room justification adds to a line: the advance of its glyph runs
    /// past the line's own advance.
    fn extra(line: &parley::Line<'_, ()>) -> f32 {
        let runs: f32 = line
            .items()
            .map(|i| match i {
                parley::PositionedLayoutItem::GlyphRun(r) => r.advance(),
                parley::PositionedLayoutItem::InlineBox(b) => b.width,
            })
            .sum();
        runs - line.metrics().advance
    }
}
