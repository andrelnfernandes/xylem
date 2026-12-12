//! The text of a page of a PDF (docs/plans/viewer-pdf.md, "A pesquisa e o
//! texto"), read in the PDF process: the page is interpreted by hayro to a
//! device that keeps only the glyphs, each with its Unicode text and its
//! place, and they are put in lines in the order the page draws them.
//!
//! Each character of the text has its box on the page as drawn (from 0 to
//! 1, with its `/Rotate`, y down), for a match to be marked where it is. A
//! line break or a space put between glyphs has an empty box where it falls.

use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterCache, InterpreterSettings, SoftMask, interpret_page,
};
use hayro::hayro_syntax::page::Page;
use hayro::kurbo::{Affine, BezPath, Point, Rect};

/// The most characters taken from a page: a page of small print has a few
/// thousand; past this, a hostile one is cut.
pub const MAX_CHARS: usize = 200_000;

/// A box on the page: left, top, right, bottom, from 0 to 1.
pub type Area = (f32, f32, f32, f32);

/// The text of a page, a box for each of its characters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageText {
    pub text: String,
    pub boxes: Vec<Area>,
}

/// One glyph as the page draws it, in its pixels at a point a pixel.
struct Drawn {
    text: String,
    /// The box of the glyph: its advance across, its body up and down.
    area: Rect,
    /// Where its baseline starts, and how far a body (1 em) is.
    origin: Point,
    em: f64,
}

/// The device that keeps the glyphs.
#[derive(Default)]
struct Glyphs {
    drawn: Vec<Drawn>,
    chars: usize,
}

impl<'a> Device<'a> for Glyphs {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        // Text drawn with a stroke over its fill comes twice: once is kept.
        if matches!(mode, DrawMode::Stroke(_)) {
            return;
        }
        for glyph in run.glyphs() {
            if self.chars >= MAX_CHARS {
                return;
            }
            let Some(text) = glyph.as_unicode().map(|u| match u {
                BfString::Char(c) => c.to_string(),
                BfString::String(s) => s,
            }) else {
                continue;
            };
            let advance = match &**glyph {
                Glyph::Outline(o) => o.advance_width(),
                Glyph::Type3(t) => t.advance_width(),
            }
            .filter(|a| a.is_finite() && *a > 0.0)
            .unwrap_or(500.0);
            // Glyphs are drawn in thousandths of the body.
            let full: Affine = props.transform * glyph.transform();
            let corners = [
                full * Point::new(0.0, -200.0),
                full * Point::new(f64::from(advance), -200.0),
                full * Point::new(0.0, 800.0),
                full * Point::new(f64::from(advance), 800.0),
            ];
            let area = corners
                .iter()
                .skip(1)
                .fold(Rect::from_points(corners[0], corners[0]), |r, p| {
                    r.union_pt(*p)
                });
            let origin = full * Point::ZERO;
            let em = (full * Point::new(0.0, 1000.0) - origin).hypot();
            if !(area.is_finite() && em.is_finite()) {
                continue;
            }
            self.chars += text.chars().count();
            self.drawn.push(Drawn {
                text: unligature(&text),
                area,
                origin,
                em,
            });
        }
    }
}

/// A ligature as its letters: `ﬁ` is searched as `fi`.
fn unligature(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\u{FB00}' => out.push_str("ff"),
            '\u{FB01}' => out.push_str("fi"),
            '\u{FB02}' => out.push_str("fl"),
            '\u{FB03}' => out.push_str("ffi"),
            '\u{FB04}' => out.push_str("ffl"),
            '\u{FB05}' | '\u{FB06}' => out.push_str("st"),
            c => out.push(c),
        }
    }
    out
}

/// The text of `page`, in lines.
pub fn read<'a>(page: &Page<'a>, cache: &InterpreterCache<'a>) -> PageText {
    let (w, h) = page.render_dimensions();
    let transform = page.initial_transform(true).to_kurbo();
    let target = Rect::new(0.0, 0.0, f64::from(w), f64::from(h));
    let mut glyphs = Glyphs::default();
    let mut ctx = Context::new(
        transform,
        target,
        cache,
        page.xref(),
        InterpreterSettings::default(),
    );
    interpret_page(page, &mut ctx, &mut glyphs);
    lines(&glyphs.drawn, (f64::from(w), f64::from(h)))
}

/// The glyphs in lines: a new line when the baseline moves by half a body
/// or the text goes back to the left; a space when the gap between two
/// glyphs passes a sixth of a body and neither is a space.
fn lines(drawn: &[Drawn], size: (f64, f64)) -> PageText {
    let share = |r: Rect| -> Area {
        let f = |v: f64, of: f64| (v / of).clamp(-1.0, 2.0) as f32;
        (
            f(r.x0, size.0),
            f(r.y0, size.1),
            f(r.x1, size.0),
            f(r.y1, size.1),
        )
    };
    let mut out = PageText::default();
    let mut last: Option<&Drawn> = None;
    for g in drawn {
        if let Some(prev) = last {
            let em = prev.em.max(g.em).max(1e-6);
            let new_line =
                (g.origin.y - prev.origin.y).abs() > em / 2.0 || g.area.x0 < prev.area.x0 - em;
            let spaced = g.area.x0 - prev.area.x1 > em / 6.0
                && !prev.text.ends_with(char::is_whitespace)
                && !g.text.starts_with(char::is_whitespace);
            let at = Rect::new(prev.area.x1, prev.area.y0, prev.area.x1, prev.area.y1);
            if new_line {
                out.text.push('\n');
                out.boxes.push(share(at));
            } else if spaced {
                out.text.push(' ');
                out.boxes.push(share(at));
            }
        }
        // Several characters from one glyph share its box, in equal parts.
        // Any white space (a tab, a no-break space) is a space, and never
        // two in a row: the text is searched as it reads.
        let n = g.text.chars().count().max(1) as f64;
        for (i, c) in g.text.chars().enumerate() {
            let c = if c.is_whitespace() { ' ' } else { c };
            if c == ' ' && (out.text.is_empty() || out.text.ends_with([' ', '\n'])) {
                continue;
            }
            let width = g.area.width() / n;
            let x0 = g.area.x0 + width * i as f64;
            out.text.push(c);
            out.boxes
                .push(share(Rect::new(x0, g.area.y0, x0 + width, g.area.y1)));
        }
        last = Some(g);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::pdf::testing::{raw, stream};
    use hayro::hayro_syntax::Pdf;

    fn text_of(content: &str) -> PageText {
        let pdf = Pdf::new(raw(&[
            (1, "<< /Type /Catalog /Pages 2 0 R >>".into()),
            (2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into()),
            (
                3,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 4 0 R \
                 /Resources << /Font << /F1 5 0 R >> >> >>"
                    .into(),
            ),
            (4, stream(content)),
            (
                5,
                "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
            ),
        ]))
        .unwrap();
        let cache = InterpreterCache::new();
        read(&pdf.pages()[0], &cache)
    }

    #[test]
    fn the_glyphs_go_in_lines_with_the_spaces_between_words() {
        let t = text_of(
            "BT /F1 20 Tf 100 700 Td (Hello) Tj 60 0 Td (world) Tj ET \
             BT /F1 20 Tf 100 600 Td (Second line) Tj ET",
        );
        assert_eq!(t.text, "Hello world\nSecond line");
        assert_eq!(t.boxes.len(), t.text.chars().count());
        // The H: from x 100 of 600, its body around the baseline at 700 of
        // 800 from the bottom (y down: 100).
        let h = t.boxes[0];
        assert!((h.0 - 100.0 / 600.0).abs() < 1e-4, "{h:?}");
        assert!(h.1 < 100.0 / 800.0 && h.3 > 100.0 / 800.0, "{h:?}");
        // The space put between the words, and the line break, have no
        // width.
        let space = t.boxes[5];
        assert_eq!(space.0, space.2);
    }

    #[test]
    fn white_space_of_any_kind_is_one_space() {
        // Words parted by tabs drawn as glyphs, as some PDFs have them.
        let t = text_of("BT /F1 20 Tf 100 700 Td (one\\t) Tj 60 0 Td (\\ttwo  three) Tj ET");
        assert_eq!(t.text, "one two three");
        assert_eq!(t.boxes.len(), t.text.chars().count());
    }

    #[test]
    fn ligatures_are_their_letters_and_nothing_hidden_is_lost() {
        assert_eq!(unligature("\u{FB01}nd \u{FB04}"), "find ffl");
        // Text that is not drawn (render mode 3, as over a scanned page) is
        // text all the same.
        let t = text_of("BT 3 Tr /F1 12 Tf 50 50 Td (hidden) Tj ET");
        assert_eq!(t.text, "hidden");
        // A page with no text.
        assert_eq!(text_of("0 0 1 1 re f").text, "");
    }
}
