//! A page of a chapter laid out, drawn by vello_cpu: black glyphs on white
//! paper, with the lines under and through the text that asked for them, and
//! the rules across the column. Glyphs are drawn without hinting, which
//! reads no instructions of the font.

use vello_cpu::color::palette::css::{BLACK, WHITE};
use vello_cpu::kurbo::{Affine, Rect};
use vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};

use super::layout::Typeset;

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
    fn a_page_is_ink_inside_the_margins_and_paper_outside() {
        let mut fonts = Fonts::new();
        let s = Settings {
            width: 600.0,
            height: 800.0,
            margin: 40.0,
            size: 20.0,
            justify: true,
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
