//! The viewer's side: starts the PDF process, asks, waits with a deadline,
//! kills it on Esc or when the time is up, and starts another when it dies.
//! Nothing it answers is trusted: frames have ceilings and every answer is
//! checked (`protocol`).

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::protocol::{
    Document, Entry, Fact, Layout, Link, MAX_DOCUMENT, MAX_FACTS_REPLY, MAX_MEMORY, MAX_STRUCTURE,
    MAX_TEXT, Picture, Refusal, Render, Reply, Request, picture_limit,
};
use super::worker::ARG;
use crate::viewer::worker::process::{Death, Process};
pub use crate::viewer::worker::process::{sandbox_on, set_sandbox};

/// Decision 2 of docs/plans/viewer-pdf.md: a page drawn, and the file opened.
pub const DRAW_TIME: Duration = Duration::from_secs(10);
pub const OPEN_TIME: Duration = Duration::from_secs(10);
/// How many deaths in a row before the PDF is given up.
pub const MAX_DEATHS: u32 = 3;
/// Why a request did not give what was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The process answered that it would not (and lives on).
    Refused(Refusal),
    /// The process ran out of the memory it is allowed, and died.
    OutOfMemory,
    /// It took longer than allowed, and was killed.
    TooLong,
    /// It died some other way, or answered something that is not an answer.
    Crashed,
    /// Esc: it was killed because no one waits for it any more.
    Cancelled,
    /// It died `MAX_DEATHS` times in a row on this PDF.
    GaveUp,
    /// It could not be started.
    Start,
    /// It tried a call the kernel does not let it make, shut in as it is
    /// (`crate::viewer::worker::sandbox`), and was killed.
    Forbidden,
}

impl From<Death> for Failure {
    fn from(death: Death) -> Self {
        match death {
            Death::OutOfMemory => Failure::OutOfMemory,
            Death::TooLong => Failure::TooLong,
            Death::Crashed => Failure::Crashed,
            Death::Cancelled => Failure::Cancelled,
            Death::Start => Failure::Start,
            Death::Forbidden => Failure::Forbidden,
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Failure::Refused(Refusal::Invalid) => "not a PDF that can be read",
            Failure::Refused(Refusal::Password) => "this PDF needs a password",
            Failure::Refused(Refusal::Encryption) => "encrypted in a way that cannot be read",
            Failure::Refused(Refusal::TooBig) => "too big to be read",
            Failure::Refused(Refusal::Unreadable) => "the file could not be read",
            Failure::Refused(Refusal::NoPage) => "no such page",
            Failure::Refused(Refusal::TooLarge) => "too large to be drawn",
            Failure::Refused(Refusal::BadRequest) => "a request out of order",
            Failure::Refused(Refusal::Panic) => "the reader failed on this page",
            Failure::OutOfMemory => "out of memory",
            Failure::TooLong => "took too long",
            Failure::Crashed => "the reader stopped",
            Failure::Cancelled => "cancelled",
            Failure::GaveUp => "the reader stopped too many times on this PDF",
            Failure::Start => "the reader could not be started",
            Failure::Forbidden => "the reader tried something it may not do, and was stopped",
        };
        f.write_str(text)
    }
}

/// How the process is run; `Settings::default()` in the viewer, smaller in
/// the tests.
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub memory: u64,
    pub open_time: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            memory: MAX_MEMORY,
            open_time: OPEN_TIME,
        }
    }
}

/// Title, author and pages of a PDF, for seeK's columns: asked of the same
/// shut-in process the viewer uses, which reads the Info dictionary; the
/// pages are those it counted when it opened the file.
pub(crate) fn doc_meta(path: &Path) -> Option<crate::meta::Doc> {
    static NO: AtomicBool = AtomicBool::new(false);
    let settings = Settings {
        memory: 512 << 20,
        open_time: Duration::from_secs(5),
    };
    let mut pdf = Pdf::open(path, "", settings, &NO).ok()?;
    let pages = Some(pdf.pages().len() as i64);
    let facts = pdf.facts(&NO).unwrap_or_default();
    let get = |fact: Fact| {
        facts
            .iter()
            .find(|(f, v)| *f == fact && !v.trim().is_empty())
            .map(|(_, v)| v.trim().to_string())
    };
    Some(crate::meta::Doc {
        title: get(Fact::Title),
        author: get(Fact::Author),
        pages,
    })
}

/// A PDF being read: the process, and what it said when it opened it.
pub struct Pdf {
    path: PathBuf,
    password: String,
    settings: Settings,
    document: Document,
    process: Option<Process>,
    deaths: u32,
}

impl Pdf {
    /// Starts the process and opens `path` (with `password`, empty for
    /// none).
    pub fn open(
        path: &Path,
        password: &str,
        settings: Settings,
        stop: &AtomicBool,
    ) -> Result<Pdf, Failure> {
        let (process, document) = start(path, password, settings, stop)?;
        Ok(Pdf {
            path: path.to_path_buf(),
            password: password.to_string(),
            settings,
            document,
            process: Some(process),
            deaths: 0,
        })
    }

    pub fn version(&self) -> &str {
        &self.document.version
    }

    /// The size of each page in points, with its `/Rotate`.
    pub fn pages(&self) -> &[(f32, f32)] {
        &self.document.pages
    }

    /// The contents and the labels of the pages.
    pub fn structure(&mut self, stop: &AtomicBool) -> Result<(Vec<Entry>, Vec<String>), Failure> {
        match self.ask(&Request::Structure, MAX_STRUCTURE, OPEN_TIME, stop)? {
            Reply::Structure { contents, labels } => Ok((contents, labels)),
            Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
            _ => Err(Failure::Crashed),
        }
    }

    /// The links on page `page` (from 0).
    pub fn links(&mut self, page: u32, stop: &AtomicBool) -> Result<Vec<Link>, Failure> {
        match self.ask(&Request::Links { page }, MAX_STRUCTURE, DRAW_TIME, stop)? {
            Reply::Links(links) => Ok(links),
            Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
            _ => Err(Failure::Crashed),
        }
    }

    /// The text of page `page` (from 0), a box for each character.
    pub fn text(&mut self, page: u32, stop: &AtomicBool) -> Result<super::text::PageText, Failure> {
        match self.ask(&Request::Text { page }, MAX_TEXT, DRAW_TIME, stop)? {
            Reply::Text(t) => Ok(t),
            Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
            _ => Err(Failure::Crashed),
        }
    }

    /// What the PDF says of itself, for the report.
    pub fn facts(&mut self, stop: &AtomicBool) -> Result<Vec<(Fact, String)>, Failure> {
        match self.ask(&Request::Facts, MAX_FACTS_REPLY, OPEN_TIME, stop)? {
            Reply::Facts(facts) => Ok(facts),
            Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
            _ => Err(Failure::Crashed),
        }
    }

    /// How the process is shut in.
    pub fn shut(&self) -> crate::viewer::worker::sandbox::Shut {
        self.document.shut
    }

    /// How the pages go together, and whether it reads from right to left.
    pub fn layout(&self) -> (Layout, bool) {
        (self.document.layout, self.document.rtl)
    }

    /// A request other than a drawing, to the process (started again if it
    /// died), under the same count of deaths.
    fn ask(
        &mut self,
        request: &Request,
        ceiling: u32,
        time: Duration,
        stop: &AtomicBool,
    ) -> Result<Reply, Failure> {
        if self.deaths >= MAX_DEATHS {
            return Err(Failure::GaveUp);
        }
        self.alive_process(stop)?;
        let Some(process) = self.process.as_mut() else {
            return Err(Failure::Start);
        };
        match process.ask(request, ceiling, 0, time, stop) {
            Ok(reply) => Ok(reply),
            Err(failure) => {
                self.process = None;
                self.died(&failure);
                Err(failure)
            }
        }
    }

    /// The process, started again if it died.
    fn alive_process(&mut self, stop: &AtomicBool) -> Result<(), Failure> {
        if self.process.is_some() {
            return Ok(());
        }
        let (p, document) = match start(&self.path, &self.password, self.settings, stop) {
            Ok(started) => started,
            Err(failure) => {
                self.died(&failure);
                return Err(failure);
            }
        };
        // Another file in its place since the first opening: nothing read
        // from it would be at the right page.
        if document != self.document {
            self.deaths = MAX_DEATHS;
            return Err(Failure::GaveUp);
        }
        self.process = Some(p);
        Ok(())
    }

    /// Draws a page. A process that dies drawing it is replaced at the next
    /// request; after `MAX_DEATHS` in a row, every request is `GaveUp`.
    pub fn render(
        &mut self,
        render: &Render,
        time: Duration,
        stop: &AtomicBool,
    ) -> Result<Picture, Failure> {
        if self.deaths >= MAX_DEATHS {
            return Err(Failure::GaveUp);
        }
        self.alive_process(stop)?;
        let Some(process) = self.process.as_mut() else {
            return Err(Failure::Start);
        };
        let answer = process.ask(
            &Request::Render(*render),
            picture_limit(render.max_pixels),
            render.max_pixels,
            time,
            stop,
        );
        match answer {
            Ok(Reply::Picture(p)) => {
                self.deaths = 0;
                Ok(p)
            }
            Ok(Reply::Failed(refusal)) => Err(Failure::Refused(refusal)),
            Ok(
                Reply::Opened(_)
                | Reply::Structure { .. }
                | Reply::Links(_)
                | Reply::Text(_)
                | Reply::Facts(_),
            ) => {
                self.process = None;
                self.died(&Failure::Crashed);
                Err(Failure::Crashed)
            }
            Err(failure) => {
                self.process = None;
                self.died(&failure);
                Err(failure)
            }
        }
    }

    fn died(&mut self, failure: &Failure) {
        if !matches!(failure, Failure::Cancelled | Failure::Refused(_)) {
            self.deaths += 1;
        }
    }

    /// The process is alive (for the tests).
    #[cfg(test)]
    fn alive(&self) -> bool {
        self.process.is_some()
    }
}

/// Starts a process on `path` and opens it.
fn start(
    path: &Path,
    password: &str,
    settings: Settings,
    stop: &AtomicBool,
) -> Result<(Process, Document), Failure> {
    let mut process = Process::start(ARG, path, settings.memory)?;
    let answer = process.ask(
        &Request::Open {
            password: password.to_string(),
        },
        MAX_DOCUMENT,
        0,
        settings.open_time,
        stop,
    )?;
    match answer {
        Reply::Opened(document) => Ok((process, document)),
        Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
        Reply::Picture(_)
        | Reply::Structure { .. }
        | Reply::Links(_)
        | Reply::Text(_)
        | Reply::Facts(_) => Err(Failure::Crashed),
    }
}

/// The PDF's requests, over the process's frames.
trait Asks {
    /// Sends `request` and waits for its answer, of at most `ceiling` bytes.
    /// Any failure here leaves the process dead.
    fn ask(
        &mut self,
        request: &Request,
        ceiling: u32,
        max_pixels: u64,
        time: Duration,
        stop: &AtomicBool,
    ) -> Result<Reply, Failure>;
}

impl Asks for Process {
    fn ask(
        &mut self,
        request: &Request,
        ceiling: u32,
        max_pixels: u64,
        time: Duration,
        stop: &AtomicBool,
    ) -> Result<Reply, Failure> {
        let frame = self.ask_frame(&request.encode(), ceiling, time, stop)?;
        Reply::decode(&frame, max_pixels).map_err(|_| {
            self.kill();
            Failure::Crashed
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{SQUARE, encrypted, pdf};
    use super::*;
    use std::io::Write;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    const SMALL: Settings = Settings {
        memory: 512 << 20,
        open_time: Duration::from_secs(20),
    };
    static NO: AtomicBool = AtomicBool::new(false);

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn whole(page: u32, scale: f32, turns: u8) -> Render {
        Render {
            page,
            scale,
            turns,
            region: None,
            max_pixels: u64::MAX,
        }
    }

    fn pixel(p: &Picture, x: u32, y: u32) -> [u8; 4] {
        let at = ((y * p.width + x) * 4) as usize;
        p.rgba[at..at + 4].try_into().unwrap()
    }

    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const WHITE: [u8; 4] = [255, 255, 255, 255];

    /// zlib of `len` zero bytes, made a MiB at a time.
    fn zeros(len: u64) -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        let block = vec![0; 1 << 20];
        let mut left = len;
        while left > 0 {
            let n = left.min(block.len() as u64) as usize;
            z.write_all(&block[..n]).unwrap();
            left -= n as u64;
        }
        z.finish().unwrap()
    }

    #[test]
    fn seek_asks_a_pdf_its_title_author_and_pages() {
        use crate::viewer::pdf::testing::{raw_with, stream};
        let tmp = crate::testing::tempdir();
        let objects = [
            (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
            (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into()),
            (
                3,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 5 0 R >>".into(),
            ),
            (
                4,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 5 0 R >>".into(),
            ),
            (5, stream("0 0 0 rg 0 0 100 100 re f")),
            (
                9,
                "<< /Title (Um t\\355tulo) /Author <FEFF0041006E0061> >>".into(),
            ),
        ];
        let path = write(tmp.path(), "a.pdf", &raw_with(&objects, "/Info 9 0 R"));
        let doc = doc_meta(&path).expect("it opens");
        assert_eq!(doc.title.as_deref(), Some("Um título"));
        assert_eq!(doc.author.as_deref(), Some("Ana"));
        assert_eq!(doc.pages, Some(2));
        let bad = write(tmp.path(), "b.pdf", b"%PDF-1.4 nothing");
        assert_eq!(doc_meta(&bad).and_then(|d| d.pages), None);
    }

    #[test]
    fn a_page_is_drawn_at_its_scale_and_turned() {
        let tmp = crate::testing::tempdir();
        let path = write(tmp.path(), "a.pdf", &pdf(&[(SQUARE, false)]));
        let mut doc = Pdf::open(&path, "", SMALL, &NO).unwrap();
        assert_eq!(doc.pages(), &[(612.0, 792.0)]);
        assert!(!doc.version().is_empty());
        let p = doc.render(&whole(0, 1.0, 0), DRAW_TIME, &NO).unwrap();
        assert_eq!((p.width, p.height), (612, 792));
        // The square is at the bottom left (PDF has y up).
        assert_eq!(pixel(&p, 10, 782), BLACK);
        assert_eq!(pixel(&p, 10, 10), WHITE);
        assert_eq!(pixel(&p, 600, 782), WHITE);
        // Twice the scale: twice the pixels a side.
        let p = doc.render(&whole(0, 2.0, 0), DRAW_TIME, &NO).unwrap();
        assert_eq!((p.width, p.height), (1224, 1584));
        assert_eq!(pixel(&p, 190, 1574), BLACK);
        // A quarter turn clockwise: the bottom left goes to the top left.
        let p = doc.render(&whole(0, 1.0, 1), DRAW_TIME, &NO).unwrap();
        assert_eq!((p.width, p.height), (792, 612));
        assert_eq!(pixel(&p, 10, 10), BLACK);
        assert_eq!(pixel(&p, 10, 600), WHITE);
        // Half a turn: to the top right; three quarters: to the bottom right.
        let p = doc.render(&whole(0, 1.0, 2), DRAW_TIME, &NO).unwrap();
        assert_eq!(pixel(&p, 600, 10), BLACK);
        let p = doc.render(&whole(0, 1.0, 3), DRAW_TIME, &NO).unwrap();
        assert_eq!((p.width, p.height), (792, 612));
        assert_eq!(pixel(&p, 780, 600), BLACK);
    }

    #[test]
    fn a_part_of_the_page_is_drawn_alone() {
        let tmp = crate::testing::tempdir();
        let path = write(tmp.path(), "a.pdf", &pdf(&[(SQUARE, false)]));
        let mut doc = Pdf::open(&path, "", SMALL, &NO).unwrap();
        let mut r = whole(0, 2.0, 0);
        // The bottom left 300 x 300 pixels of the page at twice its size:
        // the square fills the first 200.
        r.region = Some(super::super::protocol::Region {
            x: 0,
            y: 1584 - 300,
            width: 300,
            height: 300,
        });
        let p = doc.render(&r, DRAW_TIME, &NO).unwrap();
        assert_eq!((p.width, p.height), (300, 300));
        assert_eq!(pixel(&p, 10, 290), BLACK);
        assert_eq!(pixel(&p, 190, 110), BLACK);
        assert_eq!(pixel(&p, 290, 10), WHITE);
    }

    #[test]
    fn a_drawing_above_its_ceiling_is_refused() {
        let tmp = crate::testing::tempdir();
        let path = write(tmp.path(), "a.pdf", &pdf(&[(SQUARE, false)]));
        let mut doc = Pdf::open(&path, "", SMALL, &NO).unwrap();
        let mut r = whole(0, 1.0, 0);
        r.max_pixels = 1000;
        let refused = Err(Failure::Refused(Refusal::TooLarge));
        assert_eq!(doc.render(&r, DRAW_TIME, &NO), refused);
        // 64 times an A4 is 39168 pixels a side, still under 65535, but
        // far above the 24 million pixels.
        assert_eq!(doc.render(&whole(0, 64.0, 0), DRAW_TIME, &NO), refused);
        for scale in [f32::NAN, 0.0, -1.0, 65.0] {
            assert_eq!(doc.render(&whole(0, scale, 0), DRAW_TIME, &NO), refused);
        }
        assert_eq!(
            doc.render(&whole(1, 1.0, 0), DRAW_TIME, &NO),
            Err(Failure::Refused(Refusal::NoPage))
        );
        // Refusals do not kill it.
        assert!(doc.alive());
        assert!(doc.render(&whole(0, 0.5, 0), DRAW_TIME, &NO).is_ok());
    }

    #[test]
    fn an_encrypted_pdf_opens_only_with_its_password() {
        let tmp = crate::testing::tempdir();
        let path = write(
            tmp.path(),
            "secret.pdf",
            &encrypted(&[(SQUARE, false)], "sesame"),
        );
        let password = Err(Failure::Refused(Refusal::Password));
        assert_eq!(Pdf::open(&path, "", SMALL, &NO).map(|_| ()), password);
        assert_eq!(Pdf::open(&path, "sesam", SMALL, &NO).map(|_| ()), password);
        let mut doc = Pdf::open(&path, "sesame", SMALL, &NO).unwrap();
        // The page is drawn from the stream decrypted.
        let p = doc.render(&whole(0, 1.0, 0), DRAW_TIME, &NO).unwrap();
        assert_eq!(pixel(&p, 10, 782), BLACK);
    }

    #[test]
    fn what_is_not_a_pdf_is_refused() {
        let tmp = crate::testing::tempdir();
        for (name, bytes) in [
            ("empty.pdf", &b""[..]),
            ("text.pdf", b"just some words"),
            ("header.pdf", b"%PDF-1.7\n"),
        ] {
            let path = write(tmp.path(), name, bytes);
            assert_eq!(
                Pdf::open(&path, "", SMALL, &NO).err(),
                Some(Failure::Refused(Refusal::Invalid)),
                "{name}"
            );
        }
        assert_eq!(
            Pdf::open(&tmp.path().join("missing.pdf"), "", SMALL, &NO).err(),
            Some(Failure::Refused(Refusal::Unreadable))
        );
    }

    #[test]
    fn a_flate_bomb_kills_the_process_and_the_next_page_is_drawn() {
        let tmp = crate::testing::tempdir();
        // 1.5 GiB of zeros in some 1.5 MB, three times the memory allowed.
        let bomb = zeros(3 << 29);
        let path = write(
            tmp.path(),
            "bomb.pdf",
            &pdf(&[(&bomb, true), (SQUARE, false)]),
        );
        let mut doc = Pdf::open(&path, "", SMALL, &NO).unwrap();
        assert_eq!(doc.pages().len(), 2);
        assert_eq!(
            doc.render(&whole(0, 1.0, 0), DRAW_TIME, &NO),
            Err(Failure::OutOfMemory)
        );
        assert!(!doc.alive());
        // Another process, and the page after it.
        let p = doc.render(&whole(1, 1.0, 0), DRAW_TIME, &NO).unwrap();
        assert_eq!(pixel(&p, 10, 782), BLACK);
        assert!(doc.alive());
    }

    /// A page of three million squares outside of it: slow to read, and
    /// nothing kept, so it ends by time and not by memory (a million
    /// squares on the page run out of 512 MiB: the drawing keeps them all
    /// until the end).
    fn slow_page() -> Vec<u8> {
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
        for _ in 0..3_000_000 {
            z.write_all(b"9000 9000 1 1 re f\n").unwrap();
        }
        z.finish().unwrap()
    }

    #[test]
    fn a_page_that_takes_too_long_is_killed_and_three_deaths_give_up() {
        let tmp = crate::testing::tempdir();
        let slow = slow_page();
        let path = write(
            tmp.path(),
            "slow.pdf",
            &pdf(&[(&slow, true), (SQUARE, false)]),
        );
        let mut doc = Pdf::open(&path, "", SMALL, &NO).unwrap();
        let short = Duration::from_millis(300);
        let started = Instant::now();
        assert_eq!(
            doc.render(&whole(0, 1.0, 0), short, &NO),
            Err(Failure::TooLong)
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        // A death, then a page drawn: the count starts again.
        assert!(doc.render(&whole(1, 1.0, 0), DRAW_TIME, &NO).is_ok());
        for _ in 0..MAX_DEATHS {
            assert_eq!(
                doc.render(&whole(0, 1.0, 0), short, &NO),
                Err(Failure::TooLong)
            );
        }
        assert_eq!(
            doc.render(&whole(1, 1.0, 0), DRAW_TIME, &NO),
            Err(Failure::GaveUp)
        );
    }

    #[test]
    fn esc_kills_a_drawing_no_one_waits_for() {
        let tmp = crate::testing::tempdir();
        let slow = slow_page();
        let path = write(
            tmp.path(),
            "slow.pdf",
            &pdf(&[(&slow, true), (SQUARE, false)]),
        );
        let mut doc = Pdf::open(&path, "", SMALL, &NO).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let later = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            later.store(true, Ordering::Relaxed);
        });
        let started = Instant::now();
        assert_eq!(
            doc.render(&whole(0, 1.0, 0), DRAW_TIME, &stop),
            Err(Failure::Cancelled)
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        // A cancel is not a death.
        stop.store(false, Ordering::Relaxed);
        assert!(doc.render(&whole(1, 1.0, 0), DRAW_TIME, &stop).is_ok());
        assert_eq!(doc.deaths, 0);
    }

    #[test]
    fn a_file_changed_under_the_reader_is_given_up() {
        let tmp = crate::testing::tempdir();
        let slow = slow_page();
        let path = write(tmp.path(), "a.pdf", &pdf(&[(&slow, true), (SQUARE, false)]));
        let mut doc = Pdf::open(&path, "", SMALL, &NO).unwrap();
        let short = Duration::from_millis(300);
        assert_eq!(
            doc.render(&whole(0, 1.0, 0), short, &NO),
            Err(Failure::TooLong)
        );
        // One page now: the process that replaces the dead one opens
        // another document.
        write(tmp.path(), "a.pdf", &pdf(&[(SQUARE, false)]));
        assert_eq!(
            doc.render(&whole(0, 1.0, 0), DRAW_TIME, &NO),
            Err(Failure::GaveUp)
        );
    }

    /// A valid PDF with some of its bytes changed, cut, or nothing but
    /// noise: the reader answers, refuses or dies, and Xylem goes on.
    fn hostile() -> impl proptest::strategy::Strategy<Value = Vec<u8>> {
        use proptest::prelude::*;
        let base = pdf(&[(SQUARE, false), (SQUARE, false)]);
        let len = base.len();
        prop_oneof![
            proptest::collection::vec((0..len, any::<u8>()), 1..20).prop_map(move |changes| {
                let mut b = base.clone();
                for (at, byte) in changes {
                    b[at] = byte;
                }
                b
            }),
            (0..len).prop_map({
                let base = pdf(&[(SQUARE, false)]);
                move |cut| base[..cut.min(base.len())].to_vec()
            }),
            proptest::collection::vec(any::<u8>(), 0..2048).prop_map(|mut noise| {
                let mut b = b"%PDF-1.7\n".to_vec();
                b.append(&mut noise);
                b
            }),
        ]
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(24))]
        #[test]
        fn a_hostile_pdf_never_takes_xylem_down(bytes in hostile()) {
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "h.pdf", &bytes);
            let quick = Settings { open_time: Duration::from_secs(5), ..SMALL };
            if let Ok(mut doc) = Pdf::open(&path, "", quick, &NO) {
                for page in 0..doc.pages().len().min(3) as u32 {
                    let _ = doc.render(&whole(page, 0.5, 0), Duration::from_secs(5), &NO);
                }
            }
        }
    }
}
