//! Blocks laid out by Parley into lines, and the lines into pages.
//!
//! The look is that of a printed book until the CSS of the book is read
//! (stage 2): paragraphs touching, the first line indented after another
//! paragraph, justified or not; headings larger and bold, with room above;
//! quotes and list items set in. A page holds whole lines; a heading is not
//! left alone at the foot of a page, nor the first line of a paragraph.

use std::ops::Range;

use parley::{
    Alignment, AlignmentOptions, FontFamily, FontStyle, FontWeight, IndentOptions, Layout,
    LineHeight, StyleProperty, VerticalAlign,
};

use super::blocks::{Block, Kind};
use super::fonts::{Fonts, SERIF};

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
    /// The size of the text of a paragraph, in pixels.
    pub size: f32,
    /// Paragraphs justified.
    pub justify: bool,
}

/// A block laid out, and where it stands in the flow.
pub struct Laid {
    pub kind: Kind,
    pub layout: Layout<()>,
    /// Its left edge inside the text column, in pixels.
    pub left: f32,
}

/// Lines `lines` of block `block` on a page, the top of the first at `y`
/// (from the top of the text column).
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub block: usize,
    pub lines: Range<usize>,
    pub y: f32,
}

/// What a page holds: runs of lines, and rules across the column at a height.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Page {
    pub placed: Vec<Placed>,
    pub rules: Vec<f32>,
}

/// A chapter laid out in pages.
pub struct Typeset {
    pub settings: Settings,
    pub laid: Vec<Laid>,
    pub pages: Vec<Page>,
    /// The lines were over [`MAX_LINES`]: the end of the chapter was left.
    pub cut: bool,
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
}

/// The size of a block's text, as a share of the paragraph's.
fn scale(kind: Kind) -> f32 {
    match kind {
        Kind::Heading(1) => 1.8,
        Kind::Heading(2) => 1.5,
        Kind::Heading(3) => 1.25,
        Kind::Heading(4) => 1.1,
        Kind::Pre => 0.9,
        _ => 1.0,
    }
}

/// The room above and below a block, in lines of paragraph text.
fn room(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Heading(1 | 2) => (2.0, 1.0),
        Kind::Heading(_) => (1.5, 0.5),
        Kind::Quote | Kind::Pre => (0.5, 0.5),
        Kind::Rule => (1.0, 1.0),
        _ => (0.0, 0.0),
    }
}

/// Lays out `blocks` in pages.
pub fn typeset(blocks: &[Block], fonts: &mut Fonts, settings: Settings) -> Typeset {
    let s = Settings {
        size: settings.size.clamp(MIN_SIZE, MAX_SIZE),
        margin: settings.margin.max(0.0),
        ..settings
    };
    let line = s.size * 1.4;
    let mut laid: Vec<Laid> = Vec::with_capacity(blocks.len());
    let mut lines = 0;
    let mut cut = false;
    for (i, block) in blocks.iter().enumerate() {
        if lines >= MAX_LINES {
            cut = true;
            break;
        }
        let indent_first =
            block.kind == Kind::Paragraph && i > 0 && blocks[i - 1].kind == Kind::Paragraph;
        let left = match block.kind {
            Kind::Quote => 2.0 * s.size,
            Kind::Item => 1.5 * s.size,
            _ => 0.0,
        };
        let layout = lay_block(block, fonts, &s, s.column() - left, indent_first);
        lines += layout.len();
        laid.push(Laid {
            kind: block.kind,
            layout,
            left,
        });
    }
    let pages = paginate(&laid, &s, line);
    Typeset {
        settings: s,
        laid,
        pages,
        cut,
    }
}

/// One block laid out at `width`.
fn lay_block(
    block: &Block,
    fonts: &mut Fonts,
    s: &Settings,
    width: f32,
    indent: bool,
) -> Layout<()> {
    let size = s.size * scale(block.kind);
    let heading = matches!(block.kind, Kind::Heading(_));
    let mut builder = fonts
        .layout
        .ranged_builder(&mut fonts.fonts, &block.text, 1.0, true);
    builder.push_default(StyleProperty::FontFamily(FontFamily::named(SERIF)));
    builder.push_default(StyleProperty::FontSize(size));
    builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
        if heading { 1.2 } else { 1.4 },
    )));
    if heading {
        builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD));
    }
    for (range, look) in &block.runs {
        let range = range.clone();
        if look.bold {
            builder.push(StyleProperty::FontWeight(FontWeight::BOLD), range.clone());
        }
        if look.italic {
            builder.push(StyleProperty::FontStyle(FontStyle::Italic), range.clone());
        }
        if look.sup || look.sub {
            builder.push(StyleProperty::FontSize(size * 0.7), range.clone());
            let align = if look.sup {
                VerticalAlign::SUPER
            } else {
                VerticalAlign::SUB
            };
            builder.push(StyleProperty::VerticalAlign(align), range.clone());
        } else if look.small {
            builder.push(StyleProperty::FontSize(size * 0.85), range.clone());
        }
        if look.underline {
            builder.push(StyleProperty::Underline(true), range.clone());
        }
        if look.strike {
            builder.push(StyleProperty::Strikethrough(true), range.clone());
        }
    }
    let mut layout = builder.build(&block.text);
    if indent {
        layout.set_text_indent(1.5 * size, IndentOptions::default());
    }
    let align = match block.kind {
        Kind::Paragraph | Kind::Quote | Kind::Item if s.justify => Alignment::Justify,
        _ => Alignment::Start,
    };
    layout.set_alignment(align, AlignmentOptions::default());
    layout.break_all_lines(Some(width.max(1.0)));
    layout
}

/// The lines of the blocks put on pages, top to bottom.
fn paginate(laid: &[Laid], s: &Settings, line: f32) -> Vec<Page> {
    let rows = s.rows();
    let mut pages = vec![Page::default()];
    let mut y = 0.0f32;
    // The room owed below the block before.
    let mut owed = 0.0f32;
    for (b, block) in laid.iter().enumerate() {
        let (above, below) = room(block.kind);
        let gap = (above * line).max(owed);
        owed = below * line;
        if block.kind == Kind::Rule {
            let at = y + gap;
            if at > rows && !pages.last().is_some_and(|p| p.placed.is_empty()) {
                pages.push(Page::default());
                y = 0.0;
            } else {
                y = at;
            }
            if let Some(page) = pages.last_mut() {
                page.rules.push(y);
            }
            continue;
        }
        let heights: Vec<f32> = block
            .layout
            .lines()
            .map(|l| l.metrics().line_height)
            .collect();
        if heights.is_empty() {
            continue;
        }
        let empty = |pages: &Vec<Page>| {
            pages
                .last()
                .is_none_or(|p| p.placed.is_empty() && p.rules.is_empty())
        };
        // At the top of a page, no room above.
        let gap = if empty(&pages) { 0.0 } else { gap };
        // A heading keeps two lines of what follows with it; a paragraph
        // does not leave its first line alone at the foot of the page.
        let keep = if matches!(block.kind, Kind::Heading(_)) {
            heights.iter().sum::<f32>() + 2.0 * line
        } else {
            heights[0] + heights.get(1).copied().unwrap_or(0.0)
        };
        if y + gap + keep.min(rows) > rows && !empty(&pages) {
            pages.push(Page::default());
            y = 0.0;
        } else {
            y += gap;
        }
        let mut first = 0;
        let mut top = y;
        for (i, h) in heights.iter().enumerate() {
            if y + h > rows && i > first {
                if let Some(page) = pages.last_mut() {
                    page.placed.push(Placed {
                        block: b,
                        lines: first..i,
                        y: top,
                    });
                }
                pages.push(Page::default());
                y = 0.0;
                first = i;
                top = 0.0;
            }
            y += h;
        }
        if let Some(page) = pages.last_mut() {
            page.placed.push(Placed {
                block: b,
                lines: first..heights.len(),
                y: top,
            });
        }
    }
    if pages.len() > 1
        && pages
            .last()
            .is_some_and(|p| p.placed.is_empty() && p.rules.is_empty())
    {
        pages.pop();
    }
    pages
}

#[cfg(test)]
pub mod tests {
    use super::super::blocks::{self, Look};
    use super::*;
    use std::time::{Duration, Instant};

    pub fn settings() -> Settings {
        Settings {
            width: 600.0,
            height: 800.0,
            margin: 40.0,
            size: 20.0,
            justify: true,
        }
    }

    pub fn chapter(paragraphs: usize) -> Vec<Block> {
        let p = "<p>Lorem ipsum dolor sit amet, <em>consectetur adipiscing</em> elit, sed do \
                 eiusmod tempor incididunt ut labore et <b>dolore magna</b> aliqua. Ut enim \
                 ad minim veniam, quis nostrud exercitation ullamco laboris.</p>";
        let body = format!("<h1>Chapter One</h1>{}", p.repeat(paragraphs));
        let xhtml = format!("<html><body>{body}</body></html>");
        blocks::read(&xhtml, Instant::now() + Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn a_chapter_fills_pages_whole_lines_at_a_time() {
        let mut fonts = Fonts::new();
        let s = settings();
        let t = typeset(&chapter(40), &mut fonts, s);
        assert!(t.pages.len() > 2, "{} pages", t.pages.len());
        assert!(!t.cut);
        // Every line of every block is on exactly one page, in order.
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
        // Every line but the last spans the column (the first one indented).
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
        // The heading is larger than a paragraph.
        let h = t.laid[0]
            .layout
            .lines()
            .next()
            .unwrap()
            .metrics()
            .line_height;
        assert!(h > lines[0].metrics().line_height);
        // The bold run is set in another font than the regular text.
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
        let _ = Look::default();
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
