//! The process that reads the PDF: `xy --pdf-worker MEMORY PATH [SHUT]`. It
//! puts the ceiling on its own memory, opens the file, shuts itself in
//! (`crate::viewer::worker::sandbox`; `SHUT` is `free` when the user turned that off) before
//! reading a byte of it, then answers the requests that come on stdin, one
//! at a time, on stdout. It reads one PDF in its life: the viewer starts
//! another for another file.
//!
//! hayro has no ceiling on what a Flate stream inflates to, and nothing
//! bounds the time a page takes; here that costs this process, never Xylem
//! (docs/plans/viewer-pdf.md, "O desenho num processo à parte").

use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::kurbo::Affine;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{self, Pixmap, RasterizerSettings, RenderContext, TargetInit};
use hayro::{RenderCache, RenderSettings};

use super::protocol::{
    Document, MAX_FILE, MAX_PAGES, MAX_REQUEST, MAX_SCALE, MAX_SIDE, Picture, Refusal, Region,
    Render, Reply, Request, pixel_ceiling,
};
use crate::viewer::worker::frames::{read_frame, write_frame};
use crate::viewer::worker::limits;
use crate::viewer::worker::sandbox::{self, Shut};

/// How long the pages are looked through for the report: what is left
/// after it is said to be left.
pub const FACTS_TIME: Duration = Duration::from_secs(2);

/// The argument that starts this process.
pub const ARG: &str = "--pdf-worker";

/// The PDF, once opened. Leaked: the process reads one PDF and ends with it,
/// and the pages and the cache borrow from it.
struct Opened {
    pdf: &'static Pdf,
    cache: RenderCache<'static>,
    /// For the text, which is read with no drawing.
    text_cache: hayro::hayro_interpret::InterpreterCache<'static>,
    settings: InterpreterSettings,
}

pub use crate::viewer::worker::FREE;

/// The PDF, opened before the process is shut in, and its size then; or why
/// it could not be.
type Source = Result<(File, u64), Refusal>;

/// Runs the process; the exit code.
pub fn run(mut args: impl Iterator<Item = std::ffi::OsString>) -> i32 {
    let memory = args
        .next()
        .and_then(|m| m.to_str()?.parse::<u64>().ok())
        .unwrap_or(super::protocol::MAX_MEMORY);
    let Some(path) = args.next() else {
        return 2;
    };
    let free = args.next().is_some_and(|a| a == FREE);
    limits::apply(memory);
    // A panic is answered as a refusal. Its message alone goes to stderr,
    // which the viewer keeps the end of: a backtrace would open files, which
    // the process may no longer do.
    std::panic::set_hook(Box::new(|info| {
        let _ = writeln!(io::stderr(), "{info}");
    }));
    let source = open_file(std::path::Path::new(&path));
    let shut = if free {
        Shut::default()
    } else {
        sandbox::shut_in(source.as_ref().ok().map(|(f, _)| f))
    };
    #[cfg(debug_assertions)]
    if let Some(what) = args.next() {
        return probe(&what.to_string_lossy(), std::path::Path::new(&path));
    }
    serve(
        Some((source, shut)),
        &mut io::stdin().lock(),
        &mut BufWriter::new(io::stdout().lock()),
    );
    0
}

/// For the tests (debug builds only): tries what the process must not do
/// once shut in, says on stdout what it could, and ends. A forbidden call
/// kills it (`SIGSYS`) before it says anything.
#[cfg(debug_assertions)]
fn probe(what: &str, path: &std::path::Path) -> i32 {
    let done = match what {
        "open" => File::open(path).is_ok(),
        "create" => File::create(path.with_extension("probe")).is_ok(),
        "connect" => {
            std::net::TcpStream::connect("127.0.0.1:9").is_ok()
                || std::net::TcpListener::bind("127.0.0.1:0").is_ok()
        }
        "spawn" => std::process::Command::new("true").status().is_ok(),
        _ => return 2,
    };
    println!("{what} {}", if done { "done" } else { "refused" });
    0
}

/// Answers requests until the input ends or the output breaks. `source` is
/// taken by the first `Open`, with how the process is shut in.
fn serve(mut source: Option<(Source, Shut)>, input: &mut impl Read, output: &mut impl Write) {
    let mut opened: Option<Opened> = None;
    while let Ok(Some(frame)) = read_frame(input, MAX_REQUEST) {
        let reply = match Request::decode(&frame) {
            Ok(request) => catch_unwind(AssertUnwindSafe(|| {
                answer(&mut source, &mut opened, request)
            }))
            .unwrap_or(Reply::Failed(Refusal::Panic)),
            Err(_) => Reply::Failed(Refusal::BadRequest),
        };
        if write_frame(output, &reply.encode()).is_err() {
            return;
        }
    }
}

fn answer(
    source: &mut Option<(Source, Shut)>,
    opened: &mut Option<Opened>,
    request: Request,
) -> Reply {
    match request {
        Request::Open { password } => {
            if opened.is_some() {
                return Reply::Failed(Refusal::BadRequest);
            }
            let Some((file, shut)) = source.take() else {
                return Reply::Failed(Refusal::BadRequest);
            };
            match open(file, &password, shut) {
                Ok((now, document)) => {
                    *opened = Some(now);
                    Reply::Opened(document)
                }
                Err(refusal) => Reply::Failed(refusal),
            }
        }
        Request::Render(render) => match opened {
            Some(o) => match draw(o, &render) {
                Ok(picture) => Reply::Picture(picture),
                Err(refusal) => Reply::Failed(refusal),
            },
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Structure => match opened {
            Some(o) => {
                let read = super::structure::read(o.pdf);
                Reply::Structure {
                    contents: read.contents,
                    labels: read.labels,
                }
            }
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Links { page } => match opened {
            Some(o) if (page as usize) < o.pdf.pages().len() => {
                Reply::Links(super::structure::links(o.pdf, page as usize))
            }
            Some(_) => Reply::Failed(Refusal::NoPage),
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Facts => match opened {
            Some(o) => Reply::Facts(super::facts::read(o.pdf, Instant::now() + FACTS_TIME)),
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Text { page } => match opened {
            Some(o) => match o.pdf.pages().get(page as usize) {
                Some(p) => Reply::Text(super::text::read(p, &o.text_cache)),
                None => Reply::Failed(Refusal::NoPage),
            },
            None => Reply::Failed(Refusal::BadRequest),
        },
    }
}

fn open(source: Source, password: &str, shut: Shut) -> Result<(Opened, Document), Refusal> {
    let data = read_file(source)?;
    let pdf = Pdf::new_with_password(data, password).map_err(|e| match e {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => Refusal::Password,
        LoadPdfError::Decryption(_) => Refusal::Encryption,
        LoadPdfError::Invalid => Refusal::Invalid,
    })?;
    let pdf: &'static Pdf = Box::leak(Box::new(pdf));
    let pages = pdf.pages();
    if pages.len() > MAX_PAGES {
        return Err(Refusal::TooBig);
    }
    let sizes = pages
        .iter()
        .map(|p| {
            let (w, h) = p.render_dimensions();
            let ok = |n: f32| if n.is_finite() && n > 0.0 { n } else { 1.0 };
            (ok(w), ok(h))
        })
        .collect();
    let (layout, rtl) = super::facts::layout(pdf);
    let document = Document {
        version: version_number(&format!("{:?}", pdf.version())),
        pages: sizes,
        layout,
        rtl,
        shut,
    };
    Ok((
        Opened {
            pdf,
            cache: RenderCache::new(),
            text_cache: hayro::hayro_interpret::InterpreterCache::new(),
            settings: InterpreterSettings::default(),
        },
        document,
    ))
}

/// `Pdf17` → `1.7`; anything else, empty.
fn version_number(debug: &str) -> String {
    let digits: Vec<char> = debug.chars().filter(char::is_ascii_digit).collect();
    match digits[..] {
        [major, minor] => format!("{major}.{minor}"),
        _ => String::new(),
    }
}

/// Opens the PDF and learns its size, before the process is shut in.
fn open_file(path: &std::path::Path) -> Source {
    let file = File::open(path).map_err(|_| Refusal::Unreadable)?;
    let declared = file.metadata().map_err(|_| Refusal::Unreadable)?.len();
    Ok((file, declared))
}

/// Reads the PDF opened, within `MAX_FILE`: only `read` on its descriptor.
fn read_file(source: Source) -> Result<Vec<u8>, Refusal> {
    let (file, declared) = source?;
    if declared > MAX_FILE {
        return Err(Refusal::TooBig);
    }
    let mut data = Vec::with_capacity(declared as usize);
    // The size can change while it is read: never more than the ceiling.
    file.take(MAX_FILE + 1)
        .read_to_end(&mut data)
        .map_err(|_| Refusal::Unreadable)?;
    if data.len() as u64 > MAX_FILE {
        return Err(Refusal::TooBig);
    }
    Ok(data)
}

/// The size in pixels of the whole page at `scale`, turned by `turns`.
fn whole_size(page_size: (f32, f32), scale: f32, turns: u8) -> (f64, f64) {
    let (w, h) = (
        f64::from(page_size.0) * f64::from(scale),
        f64::from(page_size.1) * f64::from(scale),
    );
    if turns % 2 == 1 { (h, w) } else { (w, h) }
}

/// The part of the page drawn, checked against the ceilings.
fn canvas(whole: (f64, f64), region: Option<Region>, max_pixels: u64) -> Result<Region, Refusal> {
    let side = |n: f64| -> Result<u32, Refusal> {
        let n = n.round().max(1.0);
        if n > f64::from(MAX_SIDE) {
            Err(Refusal::TooLarge)
        } else {
            Ok(n as u32)
        }
    };
    let part = match region {
        None => Region {
            x: 0,
            y: 0,
            width: side(whole.0)?,
            height: side(whole.1)?,
        },
        Some(r) => {
            // Inside the page; what falls outside is cut.
            let (w, h) = (whole.0.round() as u64, whole.1.round() as u64);
            let x = u64::from(r.x).min(w.saturating_sub(1));
            let y = u64::from(r.y).min(h.saturating_sub(1));
            let width = u64::from(r.width).min(w - x);
            let height = u64::from(r.height).min(h - y);
            if width == 0 || height == 0 {
                return Err(Refusal::TooLarge);
            }
            Region {
                x: x as u32,
                y: y as u32,
                width: u32::try_from(width).map_err(|_| Refusal::TooLarge)?,
                height: u32::try_from(height).map_err(|_| Refusal::TooLarge)?,
            }
        }
    };
    let pixels = u64::from(part.width) * u64::from(part.height);
    if part.width > MAX_SIDE || part.height > MAX_SIDE || pixels > pixel_ceiling(max_pixels) {
        return Err(Refusal::TooLarge);
    }
    Ok(part)
}

/// The quarter turns clockwise of a picture `width` x `height` (pixels,
/// y down), into the turned picture.
fn turn(turns: u8, width: f64, height: f64) -> Affine {
    match turns % 4 {
        1 => Affine::new([0.0, 1.0, -1.0, 0.0, height, 0.0]),
        2 => Affine::new([-1.0, 0.0, 0.0, -1.0, width, height]),
        3 => Affine::new([0.0, -1.0, 1.0, 0.0, 0.0, width]),
        _ => Affine::IDENTITY,
    }
}

fn draw(opened: &Opened, r: &Render) -> Result<Picture, Refusal> {
    let page = opened
        .pdf
        .pages()
        .get(r.page as usize)
        .ok_or(Refusal::NoPage)?;
    if !(r.scale.is_finite() && r.scale > 0.0 && r.scale <= MAX_SCALE) {
        return Err(Refusal::TooLarge);
    }
    let size = page.render_dimensions();
    let unturned = whole_size(size, r.scale, 0);
    let whole = whole_size(size, r.scale, r.turns);
    let part = canvas(whole, r.region, r.max_pixels)?;
    let transform = Affine::translate((-f64::from(part.x), -f64::from(part.y)))
        * turn(r.turns, unturned.0, unturned.1)
        * Affine::scale(f64::from(r.scale))
        * page.initial_transform(true).to_kurbo();
    let (width, height) = (part.width as u16, part.height as u16);
    let mut ctx = RenderContext::new(width, height);
    hayro::render_into(
        page,
        &opened.cache,
        &opened.settings,
        &RenderSettings::default(),
        &mut ctx,
        transform,
    );
    ctx.flush();
    let mut pixmap = Pixmap::new(width, height);
    ctx.render_with(
        &mut pixmap,
        &mut vello_cpu::Resources::default(),
        RasterizerSettings {
            target_init: TargetInit::Clear(WHITE),
            ..Default::default()
        },
    );
    // Cleared to opaque white, so every pixel is opaque and premultiplied
    // is the same as straight.
    Ok(Picture {
        width: part.width,
        height: part.height,
        rgba: pixmap.data_as_u8_slice().to_vec(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_its_number() {
        assert_eq!(version_number("Pdf17"), "1.7");
        assert_eq!(version_number("Pdf20"), "2.0");
        assert_eq!(version_number("Other"), "");
    }

    #[test]
    fn a_turned_page_swaps_its_sides() {
        assert_eq!(whole_size((100.0, 200.0), 2.0, 0), (200.0, 400.0));
        assert_eq!(whole_size((100.0, 200.0), 2.0, 1), (400.0, 200.0));
        assert_eq!(whole_size((100.0, 200.0), 2.0, 2), (200.0, 400.0));
    }

    #[test]
    fn turning_keeps_the_picture_in_its_frame() {
        let (w, h) = (100.0, 200.0);
        for turns in 0..4 {
            let a = turn(turns, w, h);
            let (tw, th) = if turns % 2 == 1 { (h, w) } else { (w, h) };
            for (x, y) in [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)] {
                let p = a * hayro::kurbo::Point::new(x, y);
                assert!(
                    (-1e-9..=tw + 1e-9).contains(&p.x) && (-1e-9..=th + 1e-9).contains(&p.y),
                    "{turns}: {p:?}"
                );
            }
        }
        // A quarter turn clockwise takes the top left corner to the top right.
        let p = turn(1, w, h) * hayro::kurbo::Point::new(0.0, 0.0);
        assert_eq!((p.x, p.y), (h, 0.0));
    }

    #[test]
    fn the_canvas_keeps_to_the_ceilings() {
        let whole = (612.0, 792.0);
        let all = canvas(whole, None, u64::MAX).unwrap();
        assert_eq!((all.width, all.height), (612, 792));
        assert_eq!(canvas(whole, None, 612 * 792 - 1), Err(Refusal::TooLarge));
        assert_eq!(
            canvas((70_000.0, 10.0), None, u64::MAX),
            Err(Refusal::TooLarge)
        );
        // A part that goes past the page is cut at its edge.
        let part = canvas(
            whole,
            Some(Region {
                x: 600,
                y: 780,
                width: 100,
                height: 100,
            }),
            u64::MAX,
        )
        .unwrap();
        assert_eq!(
            (part.x, part.y, part.width, part.height),
            (600, 780, 12, 12)
        );
        // Outside of it altogether: its last pixel.
        let part = canvas(
            whole,
            Some(Region {
                x: u32::MAX,
                y: u32::MAX,
                width: u32::MAX,
                height: u32::MAX,
            }),
            u64::MAX,
        )
        .unwrap();
        assert_eq!((part.width, part.height), (1, 1));
        let empty = Region {
            x: 0,
            y: 0,
            width: 0,
            height: 5,
        };
        assert_eq!(canvas(whole, Some(empty), u64::MAX), Err(Refusal::TooLarge));
    }

    #[test]
    fn requests_out_of_order_are_refused() {
        let mut input = Vec::new();
        let render = Request::Render(Render {
            page: 0,
            scale: 1.0,
            turns: 0,
            region: None,
            max_pixels: 100,
        });
        write_frame(&mut input, &render.encode()).unwrap();
        write_frame(&mut input, &[0xee]).unwrap();
        let mut output = Vec::new();
        let source = open_file(std::path::Path::new("/nonexistent"));
        serve(
            Some((source, Shut::default())),
            &mut &input[..],
            &mut output,
        );
        let mut answers = &output[..];
        for _ in 0..2 {
            let frame = read_frame(&mut answers, 64).unwrap().unwrap();
            assert_eq!(
                Reply::decode(&frame, 0).unwrap(),
                Reply::Failed(Refusal::BadRequest)
            );
        }
    }
}
