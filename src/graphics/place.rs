//! Where a picture goes in a frame of cells, whatever draws it: the cells it
//! takes, the size it is shown at, and the canvas of whole cells sent.

use super::kitty::MOST_CELLS;
use crate::viewer::image::{self, Part, Picture, Shown, View};

/// How a picture is placed in a frame of cells: where, the cells it takes,
/// the size it is shown at in pixels and the size of those cells in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub x: u16,
    pub y: u16,
    pub cols: u16,
    pub rows: u16,
    /// The picture, made smaller if it must be, never larger.
    pub width: u32,
    pub height: u32,
    /// What is sent: the cells whole, with the picture in the middle.
    pub canvas: (u32, u32),
}

/// Places a picture of `size` pixels in a frame of `area` cells of `cell`
/// pixels each: whole, with its proportions, in the middle, never larger than
/// it is. `None` with no room or no pixels.
pub fn plan(size: (u32, u32), area: (u16, u16), cell: (u16, u16)) -> Option<Plan> {
    let most = MOST_CELLS as u16;
    let (cols, rows) = (area.0.min(most), area.1.min(most));
    let (cw, ch) = (u32::from(cell.0), u32::from(cell.1));
    if size.0 == 0 || size.1 == 0 || cols == 0 || rows == 0 || cw == 0 || ch == 0 {
        return None;
    }
    let (room_w, room_h) = (u32::from(cols) * cw, u32::from(rows) * ch);
    let (width, height) = if size.0 <= room_w && size.1 <= room_h {
        size
    } else {
        let (sw, sh) = (u64::from(size.0), u64::from(size.1));
        let (rw, rh) = (u64::from(room_w), u64::from(room_h));
        if sw * rh >= sh * rw {
            (room_w, ((sh * rw + sw / 2) / sw).clamp(1, rh) as u32)
        } else {
            (((sw * rh + sh / 2) / sh).clamp(1, rw) as u32, room_h)
        }
    };
    let (c, r) = (width.div_ceil(cw), height.div_ceil(ch));
    Some(Plan {
        x: (area.0 - c as u16) / 2,
        y: (area.1 - r as u16) / 2,
        cols: c as u16,
        rows: r as u16,
        width,
        height,
        canvas: (c * cw, r * ch),
    })
}

/// The picture at the size of `plan`, in the middle of a transparent canvas
/// of whole cells: the terminal then shows each pixel as one of its own.
pub(super) fn canvas(picture: &Picture, plan: &Plan, part: Part) -> Vec<u8> {
    let (w, h) = (plan.width as usize, plan.height as usize);
    let (cw, ch) = (plan.canvas.0 as usize, plan.canvas.1 as usize);
    let (kw, kh) = picture.size();
    // The whole picture is resampled with a filter that keeps text sharp; a
    // part of it, by the mean, and enlarged with its pixels as they are.
    let scaled = if part == (0, 0, kw, kh) {
        picture.scaled(plan.width, plan.height)
    } else {
        picture.sample(part, (plan.width, plan.height))
    };
    let mut out = vec![0u8; cw * ch * 4];
    let (left, top) = ((cw - w) / 2, (ch - h) / 2);
    for y in 0..h {
        let from = y * w * 4;
        let to = ((top + y) * cw + left) * 4;
        out[to..to + w * 4].copy_from_slice(&scaled[from..from + w * 4]);
    }
    out
}

/// Where a picture of `original` pixels, kept at `kept`, goes in a frame of
/// `area` cells of `cell` pixels with `view`: what of it shows, and the plan
/// of the cells.
pub fn place(
    original: (u32, u32),
    kept: (u32, u32),
    area: (u16, u16),
    cell: (u16, u16),
    view: View,
) -> Option<(Plan, Shown)> {
    // The frame in pixels, of no more cells than the protocol can number.
    let most = MOST_CELLS as u16;
    let frame = (
        u32::from(area.0.min(most)) * u32::from(cell.0),
        u32::from(area.1.min(most)) * u32::from(cell.1),
    );
    if original.0 == 0 || original.1 == 0 {
        return None;
    }
    // Whole, the picture is never made larger than it is.
    let fit = (f64::from(frame.0) / f64::from(original.0))
        .min(f64::from(frame.1) / f64::from(original.1))
        .min(1.0);
    let shown = image::layout(original, kept, frame, fit, view)?;
    Some((plan(shown.out, area, cell)?, shown))
}

/// The size a picture of `original` pixels, kept at `kept`, is sent at when
/// it shows whole in `area` cells of `cell` pixels: what
/// [`Picture::prepare`] makes beforehand.
pub fn whole_size(
    original: (u32, u32),
    kept: (u32, u32),
    area: (u16, u16),
    cell: (u16, u16),
) -> Option<(u32, u32)> {
    let (plan, _) = place(original, kept, area, cell, View::default())?;
    Some((plan.width, plan.height))
}
