//! A page of a chapter laid out, drawn by vello_cpu: black glyphs on white
//! paper, with the lines under and through the text that asked for them, and
//! the rules across the column. Glyphs are drawn without hinting, which
//! reads no instructions of the font.

use vello_cpu::color::palette::css::{BLACK, WHITE};
use vello_cpu::kurbo::{Affine, Rect};
use vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};

use super::blocks::OBJECT;
use super::layout::{SOFT_HYPHEN, Typeset};
use crate::viewer::pdf::text::{MAX_CHARS, PageText};

/// The most pixels of a page drawn, and the longest side.
pub const MAX_PIXELS: u64 = 24_000_000;
pub const MAX_SIDE: u32 = u16::MAX as u32;

/// A page drawn: RGBA, 4 bytes a pixel, opaque.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Page `index` of `t`, or `None` when there is no such page or it is larger
/// than the ceilings. Its images are left blank.
#[cfg(test)]
pub fn page(t: &Typeset, index: usize) -> Option<Picture> {
    page_with(t, index, &mut |_, _| None)
}

/// The pixels of an image of the book, by its address, at a size: RGBA,
/// row by row; `None` when it cannot be read.
pub type Pictures<'a> = dyn FnMut(&str, (u32, u32)) -> Option<Vec<u8>> + 'a;

/// Page `index` of `t`, its images from `pictures`.
pub fn page_with(t: &Typeset, index: usize, pictures: &mut Pictures<'_>) -> Option<Picture> {
    let s = &t.settings;
    let page = t.pages.get(index)?;
    let (width, height) = (s.width.round() as u32, s.height.round() as u32);
    if width == 0
        || height == 0
        || width > MAX_SIDE
        || height > MAX_SIDE
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return None;
    }
    let mut ctx = RenderContext::new(width as u16, height as u16);
    let mut resources = Resources::default();
    ctx.set_paint(BLACK);
    let thin = (s.size / 16.0).max(1.0);
    // The images to paste once the text is drawn: their address, and their
    // place and size on the page.
    let mut images: Vec<(&str, f32, f32, f32, f32)> = page
        .pictures
        .iter()
        .filter_map(|p| {
            let (path, _, _) = t.laid[p.block].picture.as_ref()?;
            Some((
                path.as_str(),
                s.margin + p.x,
                s.margin + p.y,
                p.width,
                p.height,
            ))
        })
        .collect();
    for p in &page.placed {
        let laid = &t.laid[p.block];
        let mut lines = laid.layout.lines().skip(p.lines.start).take(p.lines.len());
        let Some(first) = laid.layout.lines().nth(p.lines.start) else {
            continue;
        };
        // The layout's own coordinates of the first line, moved to its place
        // on the page.
        let ox = f64::from(s.margin + laid.left);
        let oy = f64::from(s.margin + p.y - first.metrics().block_min_coord);
        // The images set to a side that start beside these lines.
        let top = if p.lines.start == 0 {
            f32::NEG_INFINITY
        } else {
            first.metrics().block_min_coord
        };
        let bottom = laid
            .layout
            .lines()
            .nth(p.lines.end.saturating_sub(1))
            .map_or(top, |l| l.metrics().block_max_coord);
        for f in laid.floats.iter().filter(|f| f.y >= top && f.y < bottom) {
            if let Some(path) = laid.images.get(f.id) {
                let x = ox as f32 + f.x;
                let y = oy as f32 + f.y;
                images.push((path.as_str(), x, y, f.width, f.height));
            }
        }
        // The marker of an item of a list, left of its first line.
        if p.lines.start == 0
            && let Some((marker, mx, my)) = &laid.marker
        {
            let at = (ox + f64::from(*mx), oy + f64::from(*my));
            fill_layout(&mut ctx, &mut resources, marker, at);
        }
        // The hyphens of the lines broken at a soft hyphen of the book.
        for &(line, dash, hx, hy) in &laid.hyphens {
            if let Some(dash) = laid.dashes.get(dash)
                && p.lines.contains(&line)
            {
                let at = (ox + f64::from(hx), oy + f64::from(hy));
                fill_layout(&mut ctx, &mut resources, dash, at);
            }
        }
        for line in lines.by_ref() {
            for item in line.items() {
                let run = match item {
                    parley::PositionedLayoutItem::GlyphRun(run) => run,
                    parley::PositionedLayoutItem::InlineBox(b) => {
                        let path = usize::try_from(b.id)
                            .ok()
                            .and_then(|id| laid.images.get(id));
                        if let Some(path) = path {
                            let x = ox as f32 + b.x;
                            let y = oy as f32 + b.y;
                            images.push((path.as_str(), x, y, b.width, b.height));
                        }
                        continue;
                    }
                };
                let glyphs = run.positioned_glyphs().map(|g| vello_cpu::Glyph {
                    id: g.id,
                    x: g.x,
                    y: g.y,
                });
                ctx.set_transform(Affine::translate((ox, oy)));
                let size = run.run().font_size();
                let _ = ctx
                    .glyph_run(&mut resources, run.run().font())
                    .font_size(size)
                    .hint(false)
                    .fill_glyphs(glyphs);
                let style = run.style();
                let x0 = f64::from(run.offset());
                let x1 = x0 + f64::from(run.advance());
                let base = f64::from(run.baseline());
                let t = f64::from((size / 16.0).max(1.0));
                if style.underline.is_some() {
                    let y = base + f64::from(size) * 0.12;
                    ctx.fill_rect(&Rect::new(x0, y, x1, y + t));
                }
                if style.strikethrough.is_some() {
                    let y = base - f64::from(size) * 0.3;
                    ctx.fill_rect(&Rect::new(x0, y, x1, y + t));
                }
            }
        }
    }
    ctx.set_transform(Affine::IDENTITY);
    for &(y, left, right) in &page.rules {
        let y = f64::from(s.margin + y);
        let (x0, x1) = (f64::from(s.margin + left), f64::from(s.margin + right));
        ctx.fill_rect(&Rect::new(x0, y, x1, y + f64::from(thin)));
    }
    ctx.flush();
    let mut pixmap = Pixmap::new(width as u16, height as u16);
    ctx.render_with(
        &mut pixmap,
        &mut resources,
        RasterizerSettings {
            target_init: TargetInit::Clear(WHITE),
            ..Default::default()
        },
    );
    let mut rgba = pixmap.data_as_u8_slice().to_vec();
    for (path, x, y, w, h) in images {
        if !(w >= 1.0 && h >= 1.0) {
            continue;
        }
        let x = x.round().max(0.0) as u32;
        let y = y.round().max(0.0) as u32;
        let w = (w.round() as u32).min(width.saturating_sub(x));
        let h = (h.round() as u32).min(height.saturating_sub(y));
        if w == 0 || h == 0 {
            continue;
        }
        if let Some(pixels) = pictures(path, (w, h))
            && pixels.len() as u64 == u64::from(w) * u64::from(h) * 4
        {
            paste(&mut rgba, width, (x, y), (w, h), &pixels);
        }
    }
    Some(Picture {
        width,
        height,
        rgba,
    })
}

/// The glyphs of `layout`, its origin at `at`.
fn fill_layout(
    ctx: &mut RenderContext,
    resources: &mut Resources,
    layout: &parley::Layout<()>,
    at: (f64, f64),
) {
    ctx.set_transform(Affine::translate(at));
    for line in layout.lines() {
        for item in line.items() {
            if let parley::PositionedLayoutItem::GlyphRun(run) = item {
                let glyphs = run.positioned_glyphs().map(|g| vello_cpu::Glyph {
                    id: g.id,
                    x: g.x,
                    y: g.y,
                });
                let _ = ctx
                    .glyph_run(resources, run.run().font())
                    .font_size(run.run().font_size())
                    .hint(false)
                    .fill_glyphs(glyphs);
            }
        }
    }
}

/// What [`each_char`] meets on a page: a block's first line, any other
/// line, or a character (its block, its byte there, its box in pixels).
enum Met {
    Block(f32, f32),
    Line(f32, f32),
    Char(usize, usize, char, (f32, f32, f32, f32)),
}

/// Goes through the lines of page `index` of `t`, top to bottom, and the
/// characters of each, left to right, with the box of each in pixels of the
/// page (an image in a line has none). `None` when there is no such page.
fn each_char(t: &Typeset, index: usize, mut f: impl FnMut(Met)) -> Option<()> {
    let s = &t.settings;
    let page = t.pages.get(index)?;
    for p in &page.placed {
        let laid = &t.laid[p.block];
        let Some(first) = laid.layout.lines().nth(p.lines.start) else {
            continue;
        };
        let ox = s.margin + laid.left;
        let oy = s.margin + p.y - first.metrics().block_min_coord;
        f(Met::Block(ox, oy + first.metrics().block_min_coord));
        for line in laid.layout.lines().skip(p.lines.start).take(p.lines.len()) {
            let m = line.metrics();
            let (top, bottom) = (oy + m.block_min_coord, oy + m.block_max_coord);
            f(Met::Line(ox + m.offset, top));
            for item in line.items() {
                let parley::PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let mut x = ox + run.offset();
                for cluster in run.run().visual_clusters() {
                    let advance = cluster.advance();
                    let range = cluster.text_range();
                    let text = laid.text.get(range.clone()).unwrap_or("");
                    let count = text.chars().filter(|c| *c != OBJECT).count();
                    if count == 0 {
                        x += advance;
                        continue;
                    }
                    let each = advance / count as f32;
                    for (at, c) in text.char_indices().filter(|(_, c)| *c != OBJECT) {
                        f(Met::Char(
                            p.block,
                            range.start + at,
                            c,
                            (x, top, x + each, bottom),
                        ));
                        x += each;
                    }
                }
            }
        }
    }
    Some(())
}

/// The text of page `index` of `t`, for the search, with the box of each
/// character on the page (from 0 to 1): the lines of a block joined by a
/// space, so that words across a line are found; the blocks by a line end.
/// An image in a line has no character.
pub fn page_text(t: &Typeset, index: usize) -> Option<PageText> {
    let s = &t.settings;
    let (pw, ph) = (s.width.max(1.0), s.height.max(1.0));
    let mut out = PageText::default();
    // Whether the last character met was a soft hyphen: a line broken there
    // goes on with the same word.
    let mut soft = false;
    let push = |out: &mut PageText, c: char, b: (f32, f32, f32, f32)| {
        if out.boxes.len() < MAX_CHARS {
            out.text.push(c);
            out.boxes.push((b.0 / pw, b.1 / ph, b.2 / pw, b.3 / ph));
        }
    };
    each_char(t, index, |met| match met {
        Met::Block(x, y) => {
            soft = false;
            if !out.text.is_empty() {
                push(&mut out, '\n', (x, y, x, y));
            }
        }
        Met::Line(x, y) => {
            if !soft && !out.text.is_empty() && !out.text.ends_with([' ', '\n']) {
                push(&mut out, ' ', (x, y, x, y));
            }
        }
        Met::Char(_, _, SOFT_HYPHEN, _) => soft = true,
        Met::Char(_, _, c, b) => {
            soft = false;
            let c = if c.is_whitespace() { ' ' } else { c };
            push(&mut out, c, b);
        }
    })?;
    Some(out)
}

/// The links on page `index` of `t`: for each, its block, its number among
/// the links of the block, and its box on the page (from 0 to 1), one for
/// each line it is on.
pub fn page_links(t: &Typeset, index: usize) -> Option<Vec<PageLink>> {
    let s = &t.settings;
    let (pw, ph) = (s.width.max(1.0), s.height.max(1.0));
    let mut out: Vec<PageLink> = Vec::new();
    let mut line = 0usize;
    let mut last_line = usize::MAX;
    each_char(t, index, |met| match met {
        Met::Block(..) | Met::Line(..) => line += 1,
        Met::Char(block, at, c, b) => {
            if c.is_whitespace() {
                return;
            }
            let Some(n) = t.laid[block]
                .links
                .iter()
                .position(|l| l.range.contains(&at))
            else {
                return;
            };
            let b = (b.0 / pw, b.1 / ph, b.2 / pw, b.3 / ph);
            match out.last_mut() {
                Some((lb, ln, area)) if *lb == block && *ln == n && last_line == line => {
                    *area = (
                        area.0.min(b.0),
                        area.1.min(b.1),
                        area.2.max(b.2),
                        area.3.max(b.3),
                    );
                }
                _ => {
                    if out.len() < MAX_PAGE_LINKS {
                        out.push((block, n, b));
                    }
                }
            }
            last_line = line;
        }
    })?;
    Some(out)
}

/// A link on a page: its block, its number there, and its box.
pub type PageLink = (usize, usize, (f32, f32, f32, f32));

/// The most links read on a page.
pub const MAX_PAGE_LINKS: usize = 4096;

/// `pixels`, of `size`, over the page at `at`: its transparent parts show
/// the paper.
fn paste(page: &mut [u8], width: u32, at: (u32, u32), size: (u32, u32), pixels: &[u8]) {
    for row in 0..size.1 {
        for col in 0..size.0 {
            let from = ((row * size.0 + col) * 4) as usize;
            let to = (((at.1 + row) * width + at.0 + col) * 4) as usize;
            let (Some(src), Some(dst)) = (pixels.get(from..from + 4), page.get_mut(to..to + 4))
            else {
                continue;
            };
            let a = u16::from(src[3]);
            for c in 0..3 {
                let blended = (u16::from(src[c]) * a + u16::from(dst[c]) * (255 - a)) / 255;
                dst[c] = blended as u8;
            }
            dst[3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fonts::Fonts;
    use super::super::layout::{self, Settings};
    use super::*;

    #[test]
    fn the_text_of_a_page_has_a_box_for_each_character_where_it_is_drawn() {
        let mut fonts = Fonts::new();
        let s = Settings {
            width: 600.0,
            height: 800.0,
            margin: 40.0,
            size: 20.0,
            justify: true,
            join: true,
            font: Default::default(),
        };
        let t = layout::typeset(&layout::tests::chapter(40), &mut fonts, s);
        let text = page_text(&t, 0).unwrap();
        assert_eq!(text.text.chars().count(), text.boxes.len());
        assert!(
            text.text.starts_with("Chapter One\nLorem ipsum dolor"),
            "{}",
            text.text
        );
        // A paragraph is one line of the text, its lines joined by spaces.
        let first = text.text.split('\n').nth(1).unwrap();
        assert!(first.contains("veniam, quis nostrud"), "{first}");
        assert!(!text.text.contains("  "));
        // Every box is inside the text column, where the ink is.
        let (l, r) = (40.0 / 600.0 - 0.01, 560.0 / 600.0 + 0.01);
        for (c, b) in text.text.chars().zip(&text.boxes) {
            assert!(b.0 >= l && b.2 <= r && b.0 <= b.2, "{c:?} {b:?}");
            assert!(
                b.1 >= 40.0 / 800.0 - 0.01 && b.3 <= 760.0 / 800.0 + 0.01,
                "{c:?} {b:?}"
            );
        }
        // The words of the first line of the heading: left to right.
        let xs: Vec<f32> = text.boxes[..7].iter().map(|b| b.0).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "{xs:?}");
        // A word's box is over its ink, and the room after the line is not.
        let p = page(&t, 0).unwrap();
        let ink = |b: (f32, f32, f32, f32)| {
            let (x0, x1) = ((b.0 * 600.0) as u32, (b.2 * 600.0) as u32);
            let (y0, y1) = ((b.1 * 800.0) as u32, (b.3 * 800.0) as u32);
            (y0..y1)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| p.rgba[((y * 600 + x) * 4) as usize] < 128)
                .count()
        };
        let at = text.text.find("Lorem").unwrap();
        let word = text.text[..at].chars().count();
        let b = crate::viewer::pdf::texts::areas(&text, (word, word + 5));
        assert_eq!(b.len(), 1);
        assert!(ink(b[0]) > 100, "{b:?}");
        let after = (b[0].2, b[0].1, b[0].2 + (b[0].2 - b[0].0), b[0].3);
        assert!(ink(b[0]) > ink(after) / 2);
        assert!(page_text(&t, t.pages.len()).is_none());
    }

    #[test]
    fn a_page_is_ink_inside_the_margins_and_paper_outside() {
        let mut fonts = Fonts::new();
        let s = Settings {
            width: 600.0,
            height: 800.0,
            margin: 40.0,
            size: 20.0,
            justify: true,
            join: true,
            font: Default::default(),
        };
        let blocks = layout::tests::chapter(40);
        let t = layout::typeset(&blocks, &mut fonts, s);
        let p = page(&t, 0).unwrap();
        assert_eq!((p.width, p.height), (600, 800));
        let dark = |x: u32, y: u32| {
            let at = ((y * p.width + x) * 4) as usize;
            p.rgba[at] < 128
        };
        let mut ink = 0;
        let mut outside = 0;
        for y in 0..p.height {
            for x in 0..p.width {
                if dark(x, y) {
                    let inside = (35..565).contains(&x) && (30..770).contains(&y);
                    if inside {
                        ink += 1;
                    } else {
                        outside += 1;
                    }
                }
            }
        }
        assert!(ink > 20_000, "{ink} dark pixels of text");
        assert_eq!(outside, 0, "ink in the margins");
        // Every pixel is opaque.
        assert!(p.rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 255));
        // No such page, and a page over the ceilings.
        assert!(page(&t, t.pages.len()).is_none());
        let huge = layout::typeset(
            &blocks,
            &mut fonts,
            Settings {
                width: 70_000.0,
                ..s
            },
        );
        assert!(page(&huge, 0).is_none());
    }
}
