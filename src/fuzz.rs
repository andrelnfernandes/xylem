//! What the fuzz targets (`fuzz/fuzz_targets/`) call: one function a
//! target, taking the bytes the fuzzer made. Compiled with `cfg(fuzzing)`,
//! which `cargo fuzz` sets, and in the tests, which run each function over
//! the inputs kept in `fuzz/seeds/<target>/`: an input the fuzzer finds to
//! fail goes there once fixed, and is a test from then on.
//!
//! A target fails on a panic, on memory past libFuzzer's limit, and on an
//! input that takes longer than its `-timeout`. So each function here gives
//! its reader the limits the viewer gives it and a time limit well under
//! that timeout: a reader that goes on after its time is up is found as a
//! timeout. The assertions are what the rest of the program takes for
//! granted of what a reader gives back.
//!
//! The readers that take a file by its path (archives, Parquet) get the
//! bytes in a file of the process, under `XY_FUZZ_TMP` or
//! `~/.cache/xt-dev/fuzz`.

use std::io::Cursor;
use std::ops::ControlFlow;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use crate::archive;
use crate::decompress::{self, Compression, Limits};
use crate::viewer::records::{self, Budget, Cell, MAX_COLS, RecordSink, Structure};
use crate::viewer::worker::frames::read_frame;
use crate::viewer::{epub, jupyter, linux_pkg, markdown, ng, office, tree};
use crate::viewer::{pdf, table_worker, typeset};

/// The time a reader gets: libFuzzer's `-timeout` is set to more than this.
const TIME: Duration = Duration::from_secs(5);
/// What a reader may give: enough to go through its code, little enough to
/// run many times a second.
const OUTPUT: usize = 1 << 20;

/// The folder of this process's files.
fn folder() -> &'static Path {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER.get_or_init(|| {
        let base = std::env::var_os("XY_FUZZ_TMP")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache/xt-dev/fuzz"))
            })
            .unwrap_or_else(std::env::temp_dir);
        let folder = base.join(std::process::id().to_string());
        std::fs::create_dir_all(&folder).expect("a folder for the files of the fuzzing");
        folder
    })
}

/// `data` as the file `name` of this process.
fn file(name: &str, data: &[u8]) -> PathBuf {
    let path = folder().join(name);
    std::fs::write(&path, data).expect("the file of the fuzzing is written");
    path
}

/// The decompressors of `.gz`, `.xz`, `.zst` and `.bz2`: the first byte
/// says which, the rest is the file.
pub fn decompress(data: &[u8]) {
    let Some((which, input)) = data.split_first() else {
        return;
    };
    let kind = [
        Compression::Gzip,
        Compression::Xz,
        Compression::Zstd,
        Compression::Bzip2,
    ][usize::from(which % 4)];
    let _ = decompress::sniff(input);
    let limits = Limits {
        output: OUTPUT,
        dict: decompress::AUTOVIEW_DICT,
        time: TIME,
    };
    let read = decompress::decompress(input, kind, limits);
    assert!(read.data.len() <= OUTPUT, "more than the limit of output");
}

/// The archives (ZIP, 7z, TAR and its compressed kinds): the first byte
/// says which, the rest is the file. Lists it, and extracts its first
/// files.
pub fn archive(data: &[u8]) {
    use archive::Kind;
    let Some((which, input)) = data.split_first() else {
        return;
    };
    let kind = [
        Kind::Zip,
        Kind::SevenZ,
        Kind::Tar,
        Kind::TarGz,
        Kind::TarXz,
        Kind::TarBz2,
        Kind::TarZst,
    ][usize::from(which % 7)];
    let path = file("archive", input);
    let Ok(mut reader) = archive::Reader::open_as(&path, kind) else {
        return;
    };
    let Ok(entries) = reader.list() else {
        return;
    };
    for entry in &entries {
        // An entry's path is joined to a folder of the disk when it is
        // extracted: nothing in it may lead out of that folder.
        assert!(
            entry
                .path
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
            "an entry with a path that is not only names: {:?}",
            entry.path
        );
    }
    let files = entries
        .iter()
        .filter(|entry| entry.kind == archive::EntryKind::File)
        .take(3);
    for entry in files {
        let mut out = Counted(0);
        let _ = reader.extract(&entry.path, &mut out, OUTPUT as u64);
        assert!(out.0 <= OUTPUT as u64, "more extracted than the limit");
    }
}

/// Counts what is written to it.
struct Counted(u64);

impl std::io::Write for Counted {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 += buf.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// What the viewer takes for granted of what a table's reader gives.
#[derive(Default)]
struct Checked {
    columns: Option<usize>,
    records: usize,
}

impl RecordSink for Checked {
    fn sheets(&mut self, names: &[String], _: usize) {
        assert!(names.len() <= table_worker::protocol::MAX_SHEETS);
    }

    fn columns(&mut self, names: &[String]) {
        assert!(names.len() <= MAX_COLS, "more columns than the most");
        self.columns = Some(names.len());
    }

    fn columns_cut(&mut self) {}

    fn structure(&mut self, structure: Structure) {
        assert!(structure.columns.len() <= MAX_COLS);
    }

    fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
        assert!(
            cells.len() <= MAX_COLS,
            "a record of more cells than the most"
        );
        self.records += 1;
        // As the grid does: it keeps so many rows and no more.
        if self.records >= 50_000 {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }
}

/// What the viewer reads from the process of the tables: the bytes are the
/// frames of one reading, each with its length before it.
pub fn table_protocol(data: &[u8]) {
    use table_worker::protocol::{Answer, MAX_EVENTS, Replay, Request};
    let _ = Request::decode(data);
    let mut input = Cursor::new(data);
    let mut replay = Replay::default();
    let mut sink = Checked::default();
    while let Ok(Some(frame)) = read_frame(&mut input, MAX_EVENTS) {
        match replay.frame(&frame, &mut sink) {
            Ok(Answer::More) => {}
            _ => break,
        }
    }
}

/// What the viewer reads from the process of the PDF, and what that
/// process reads from the viewer.
pub fn pdf_protocol(data: &[u8]) {
    use pdf::protocol::{MAX_PIXELS, Reply, Request};
    let _ = Request::decode(data);
    let _ = Reply::decode(data, MAX_PIXELS);
    // Autoview asks for a smaller picture.
    let _ = Reply::decode(data, 1 << 20);
}

/// What the viewer reads from the process that decodes an image, within
/// the limits of Autoview and of V, and what that process reads from the
/// viewer.
pub fn image_protocol(data: &[u8]) {
    use crate::viewer::image::{AUTOVIEW, VIEW};
    use crate::viewer::image_worker::protocol::{Answer, parse_request};
    let _ = parse_request(data);
    for limits in [AUTOVIEW, VIEW] {
        if let Ok(Answer::Decoded { size, rgba, .. }) = Answer::decode(data, limits) {
            assert!(size.0 <= limits.keep && size.1 <= limits.keep);
            assert_eq!(rgba.len() as u64, u64::from(size.0) * u64::from(size.1) * 4);
        }
    }
}

/// What the viewer reads from the process that reads a report, laid out as
/// the viewer lays it out, and what that process reads from the viewer.
pub fn report_protocol(data: &[u8]) {
    use crate::viewer::report_worker::protocol::{Answer, Request};
    let _ = Request::decode(data);
    if let Ok(Answer::Report(report)) = Answer::decode(data) {
        let doc = report.doc(TIME, 16 << 20, 80);
        let _ = doc.line_count();
    }
}

/// What the viewer reads from the process that sets a book in pages, and
/// what that process reads from the viewer.
pub fn book_protocol(data: &[u8]) {
    use typeset::protocol::{Reply, Request};
    let _ = Request::decode(data);
    let _ = Reply::decode(data, None);
    let _ = Reply::decode(data, Some((1200, 1600)));
}

/// A Parquet file: its metadata and its pages, as the process of the
/// tables reads them.
pub fn parquet(data: &[u8]) {
    let path = file("table.parquet", data);
    let Ok(file) = std::fs::File::open(&path) else {
        return;
    };
    contained(|| {
        let budget = Budget::new(TIME, u64::MAX);
        let mut sink = Checked::default();
        let _ = records::read_parquet_file(file, budget, &mut sink);
    });
}

/// Runs a reader that the program runs in a process apart, with a ceiling
/// on its memory and a `catch_unwind` around the reading. There, a panic
/// ends the reading with an error, and an allocation the system refuses
/// ends that process, which the viewer says: neither is a failure of the
/// program. The `parquet` crate does both on files that are not valid
/// (`fuzz/known/`), so a target that stopped at each would find nothing
/// else.
///
/// Let through here, while `read` runs: a panic raised outside Xylem's own
/// files (in `parquet`, `arrow` and what they call), and a refused
/// allocation, which is made a panic (`std::alloc::set_alloc_error_hook`, which only a nightly compiler
/// has). A panic raised in Xylem's own code, memory really taken past
/// libFuzzer's limit, and what the sanitizer finds fail the target as ever.
/// The sanitizer must be told to refuse a huge allocation and not to stop
/// at it: `ASAN_OPTIONS=allocator_may_return_null=1` (fuzz/README.md).
#[cfg(fuzzing)]
fn contained(read: impl FnOnce()) {
    use std::panic::{self, AssertUnwindSafe};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    const REFUSED: &str = "memory allocation refused: ";

    /// Whether the panic is one the process apart survives.
    fn survived(info: &panic::PanicHookInfo<'_>) -> bool {
        let payload = info.payload();
        let text = payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied());
        if text.is_some_and(|text| text.starts_with(REFUSED)) {
            return true;
        }
        // Not raised in a file of Xylem: in `parquet`, in `arrow`, or in a
        // crate they call (`bytes`, when a page is cut past its end).
        info.location().is_some_and(|at| {
            let file = at.file();
            !file.starts_with("src/")
                && !file.starts_with(concat!(env!("CARGO_MANIFEST_DIR"), "/src/"))
        })
    }

    // libFuzzer's hook ends the process at any panic: it is called for all
    // but the ones let through.
    let let_through = Arc::new(AtomicBool::new(false));
    let seen = let_through.clone();
    let fuzzer = Arc::new(panic::take_hook());
    let ends = fuzzer.clone();
    panic::set_hook(Box::new(move |info| {
        if survived(info) {
            seen.store(true, Ordering::Relaxed);
        } else {
            ends(info);
        }
    }));
    std::alloc::set_alloc_error_hook(|layout| panic!("{REFUSED}{} bytes", layout.size()));
    let read = panic::catch_unwind(AssertUnwindSafe(read));
    let _ = std::alloc::take_alloc_error_hook();
    panic::set_hook(Box::new(move |info| fuzzer(info)));
    if let Err(payload) = read
        && !let_through.load(Ordering::Relaxed)
    {
        panic::resume_unwind(payload);
    }
}

/// In the tests the inputs kept are read as they are.
#[cfg(not(fuzzing))]
fn contained(read: impl FnOnce()) {
    read();
}

/// The replies of an SFTP server to one session: the bytes are what the
/// server sends, from its VERSION on. The session asks for everything the
/// program asks a server for, in a fixed order, so that an input kept from
/// a real server (`write_the_first_inputs`) answers every request.
pub fn sftp(data: &[u8]) {
    sftp_session(Cursor::new(data), std::io::sink(), b"/d");
}

/// Every request the program makes, once, on the folder `dir` of the
/// server: `dir/a.txt` is a file and `dir/link` a link to it. An answer
/// that makes no sense ends the requests after it (the session is out of
/// step), which is the client's rule and not a failure.
fn sftp_session<R: std::io::Read, W: std::io::Write>(reader: R, writer: W, dir: &[u8]) {
    use crate::remote::sftp::{READ_CHUNK, Sftp};
    let at = |name: &str| [dir, b"/", name.as_bytes()].concat();
    let Ok(mut sftp) = Sftp::init(reader, writer) else {
        return;
    };
    let _ = sftp.realpath(b".");
    let _ = sftp.stat(dir);
    let _ = sftp.lstat(&at("link"));
    let _ = sftp.read_link(&at("link"));
    if let Ok(entries) = sftp.list_dir(dir) {
        for entry in entries {
            // A name is joined to the folder listed: it must be one name.
            assert!(
                !entry.name.is_empty()
                    && entry.name != b"."
                    && entry.name != b".."
                    && !entry.name.contains(&b'/')
                    && !entry.name.contains(&0),
                "a name of a remote folder that is not one name: {:?}",
                entry.name
            );
        }
    }
    let _ = sftp.filesystem(dir);
    if let Ok(handle) = sftp.open(&at("a.txt")) {
        let mut offset = 0;
        for _ in 0..3 {
            match sftp.read(&handle, offset, READ_CHUNK) {
                Ok(chunk) if !chunk.is_empty() => offset += chunk.len() as u64,
                _ => break,
            }
        }
        let _ = sftp.fstat(&handle);
        let _ = sftp.close_file(&handle);
    }
    let _ = sftp.mkdir(&at("sub"));
    if let Ok(handle) = sftp.create_new(&at("sub/new")) {
        // More than the writes sent before an answer is waited for.
        let _ = sftp.write_all(&handle, 0, &vec![b'x'; 20 * 32 * 1024]);
        let _ = sftp.fsetstat(&handle, 0o600, Some(1_700_000_000));
        let _ = sftp.close_file(&handle);
    }
    if let Ok(handle) = sftp.open_rewrite(&at("sub/new")) {
        let _ = sftp.write_all(&handle, 0, b"again");
        let _ = sftp.close_file(&handle);
    }
    let _ = sftp.set_mode(&at("sub/new"), 0o644);
    let _ = sftp.set_times(&at("sub/new"), 1_700_000_000, 1_700_000_000);
    let _ = sftp.rename(&at("sub/new"), &at("sub/renamed"), sftp.can_replace());
    let _ = sftp.rename(&at("sub/renamed"), &at("sub/last"), false);
    let _ = sftp.remove(&at("sub/last"));
    let _ = sftp.rmdir(&at("sub"));
}

/// The limits the viewer gives an Office document or a book when V reads
/// it, with less output: a part of 1 MiB is enough to reach the code.
fn package_limits() -> office::Limits {
    office::Limits {
        part: OUTPUT as u64,
        total: 4 * OUTPUT as u64,
        time: TIME,
        budget: 16 << 20,
    }
}

/// The bit of the first byte of `office` and `ebook` that says the rest is
/// not a ZIP but the parts of one (`packed`).
const PARTS: u8 = 0x80;

/// The ZIP an Office document or an EPUB is, from the bytes of a target.
/// With `parts`, the bytes are the parts of the package and not the
/// package: each ends at a byte 0, and its name is its first line. They
/// are stored in a ZIP made here.
///
/// A ZIP holds the CRC of each part and the reader refuses a part that
/// does not match its own, so a byte the fuzzer changed inside a part of a
/// real ZIP only makes that part go missing. Given the parts, it changes
/// the XML the reader reads. The ZIP itself, as a file not to be trusted,
/// is what the bytes are without `parts`, and what `archive` reads.
fn packed(input: &[u8], parts: bool) -> std::borrow::Cow<'_, [u8]> {
    use std::io::Write;
    if !parts {
        return input.into();
    }
    let mut out = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    let stored =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for part in input.split(|byte| *byte == 0).take(64) {
        let (name, content) = match part.iter().position(|byte| *byte == b'\n') {
            Some(end) => (&part[..end], &part[end + 1..]),
            None => (part, &[][..]),
        };
        // A name that is there twice, or that a ZIP cannot hold, is left out.
        if zip
            .start_file(String::from_utf8_lossy(name), stored)
            .is_ok()
        {
            let _ = zip.write_all(content);
        }
    }
    let _ = zip.finish();
    out.into_inner().into()
}

/// An Office document (`.docx`, `.odt`, `.pptx`, `.odp`: the first byte
/// says which, and whether the rest is the file or its parts, see
/// `packed`): as the viewer shows it, and what the Scan says of it.
pub fn office(data: &[u8]) {
    use office::Kind;
    let Some((which, input)) = data.split_first() else {
        return;
    };
    let kind = [Kind::Word, Kind::Text, Kind::Slides, Kind::Impress][usize::from(which % 4)];
    let input = packed(input, which & PARTS != 0);
    let _ = office::render(Cursor::new(&input[..]), kind, package_limits(), 80);
    let _ = office::warnings(Cursor::new(&input[..]), kind, package_limits());
}

/// A book: the first byte says how it is read, and whether the rest is
/// the file or its parts (`packed`). An EPUB as text, with and without a
/// screen that draws pictures; an EPUB as the process that sets it in
/// pages takes it; an FB2, which is one XML file or a ZIP of one.
pub fn ebook(data: &[u8]) {
    let Some((which, input)) = data.split_first() else {
        return;
    };
    let input = packed(input, which & PARTS != 0);
    let input = &input[..];
    let nothing_read = |_: Option<&str>| crate::reading::Summary::default();
    let screen = Some(epub::PictureScreen {
        cell: (10, 20),
        rows: 40,
    });
    match which % 4 {
        0 => {
            let _ = epub::render_pictured(
                Cursor::new(input),
                package_limits(),
                80,
                None,
                false,
                &nothing_read,
            );
        }
        1 => {
            let _ = epub::render_pictured(
                Cursor::new(input),
                package_limits(),
                80,
                screen,
                true,
                &nothing_read,
            );
        }
        2 => {
            if let Ok(source) = epub::pages_source(Cursor::new(input), package_limits()) {
                assert!(source.sheets.len() <= epub::MAX_SHEETS);
                assert!(source.fonts.len() <= epub::MAX_FONTS);
            }
        }
        _ => {
            let _ = epub::fb2::render_with(input, package_limits(), 80, screen, &nothing_read);
        }
    }
}

/// What a terminal answers when asked for its graphics: every field is read
/// from it, and none is outside its ceiling.
pub fn terminal_answer(data: &[u8]) {
    crate::graphics::read_answer(data);
}

/// A torrent: walked token by token, then made the document the viewer
/// shows.
pub fn torrent(data: &[u8]) {
    use crate::viewer::torrent;
    let _ = torrent::detect(Path::new("t.torrent"), data);
    if let Ok(report) = torrent::report(data) {
        let doc = report.doc(TIME, 16 << 20, 80);
        let _ = doc.line_count();
    }
}

/// A Mobipocket book: the first byte says whether the screen draws
/// pictures; the book is read, then the first records are asked for as its
/// images.
pub fn mobipocket(data: &[u8]) {
    use crate::viewer::epub::mobi;
    let Some((which, input)) = data.split_first() else {
        return;
    };
    let nothing_read = |_: Option<&str>| crate::reading::Summary::default();
    let screen = (which & 1 != 0).then_some(epub::PictureScreen {
        cell: (10, 20),
        rows: 40,
    });
    let _ = mobi::is_mobi(Path::new("b.mobi"), input);
    if let Ok(book) = mobi::render_with(input, package_limits(), 80, screen, &nothing_read) {
        let _ = book.reading.line_count();
    }
    if let Ok(pages) = mobi::pages_source(input, package_limits()) {
        let _ = pages.chapters.len();
    }
    for id in ["0", "1", "2", "3", "65535"] {
        let _ = mobi::picture_bytes(input, package_limits(), id);
    }
}

/// A TAR read record by record, as Add copies an archive that exists: the
/// copy must read back as the same records.
pub fn tar_records(data: &[u8]) {
    archive::tar_records::fuzz(data);
}

/// A Norton Guide: read whole, then made the document the viewer shows.
pub fn norton_guide(data: &[u8]) {
    let _ = ng::is_guide(Path::new("g.ng"), data);
    if let Ok(guide) = ng::parse(data, TIME) {
        // The first screen, the first entries and the last one.
        let last = guide.screens() - 1;
        for screen in (0..guide.screens().min(8)).chain([last]) {
            let _ = ng::render(&guide, "g.ng", screen, TIME, 16 << 20, 80);
            let _ = guide.beside(screen, true);
            let _ = guide.above(screen);
            let _ = guide.has(screen, &|line| line.contains("x"));
        }
    }
}

/// A package of a Linux distribution (`.deb`, `.rpm`, Arch): the first
/// byte says which reader and whether the bytes are only the start of the
/// file, the rest is the file. Its head, the report made of it, the list
/// of files read from its data, and what the Scan says.
pub fn linux_package(data: &[u8]) {
    use linux_pkg::Format;
    use std::sync::atomic::AtomicBool;
    let Some((which, input)) = data.split_first() else {
        return;
    };
    let cut = which & 0x80 != 0;
    let format = match which % 4 {
        0 => Format::Deb,
        1 => Format::Rpm,
        2 => Format::Arch,
        // As the viewer does: by the first bytes.
        _ => match linux_pkg::detect(input) {
            Some(format) => format,
            None => return,
        },
    };
    let stop = AtomicBool::new(false);
    if let Ok(mut package) = linux_pkg::read_head(format, input, cut) {
        let _ = linux_pkg::render(&package, TIME, 16 << 20, 80);
        if format != Format::Rpm {
            let tail = linux_pkg::tail::read_tail_bytes(input, format, TIME, &stop);
            linux_pkg::apply_tail(&mut package, tail);
            let _ = linux_pkg::render(&package, TIME, 16 << 20, 80);
        }
    }
    let _ = linux_pkg::scan_bytes(input, OUTPUT as u64, TIME, &stop);
}

/// The stack of a thread the program starts, which is where a reader of
/// the viewer runs when it is not in the first thread (8 MiB there).
const STACK: usize = 2 << 20;

/// The readers of text that has parts inside parts (JSON, JSON with
/// comments, TOML, YAML, Markdown, a notebook, an FB2: the first byte says
/// which), each in a thread with the stack of a thread of the program. A
/// reader that goes one call deeper at each level of the text ends the
/// program on a text deep enough, and no `catch_unwind` holds that: here
/// it ends the target. The inputs kept are texts of each kind 3,000 levels
/// deep; a test reads them 100,000 levels deep
/// (`a_text_100_000_levels_deep_ends_no_reader`).
pub fn nesting(data: &[u8]) {
    let Some((&which, input)) = data.split_first() else {
        return;
    };
    let text = String::from_utf8_lossy(input).into_owned();
    let read = move || {
        use tree::Format;
        match which % 7 {
            0 => drop(tree::parse(Format::Json, &text, TIME)),
            1 => drop(tree::parse(Format::JsonC, &text, TIME)),
            2 => drop(tree::parse(Format::Toml, &text, TIME)),
            3 => drop(tree::parse(Format::Yaml, &text, TIME)),
            4 => drop(markdown::parse_file(&text, TIME, 16 << 20)),
            5 => drop(jupyter::render(&text, TIME, 16 << 20, 80)),
            _ => {
                let nothing_read = |_: Option<&str>| crate::reading::Summary::default();
                drop(epub::fb2::render_with(
                    text.as_bytes(),
                    package_limits(),
                    80,
                    None,
                    &nothing_read,
                ));
            }
        }
    };
    let reader = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(read)
        .expect("a thread for the reader");
    if let Err(panic) = reader.join() {
        std::panic::resume_unwind(panic);
    }
}

/// A target: the name of its folder of inputs, and its function.
#[cfg(test)]
type Target = (&'static str, fn(&[u8]));

/// The targets.
#[cfg(test)]
const TARGETS: [Target; 18] = [
    ("decompress", decompress),
    ("archive", archive),
    ("table_protocol", table_protocol),
    ("pdf_protocol", pdf_protocol),
    ("book_protocol", book_protocol),
    ("image_protocol", image_protocol),
    ("report_protocol", report_protocol),
    ("parquet", parquet),
    ("sftp", sftp),
    ("office", office),
    ("ebook", ebook),
    ("norton_guide", norton_guide),
    ("linux_package", linux_package),
    ("nesting", nesting),
    ("torrent", torrent),
    ("mobipocket", mobipocket),
    ("tar_records", tar_records),
    ("terminal_answer", terminal_answer),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn seeds() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds")
    }

    /// Every input kept passes its target. The folder is not in the package
    /// that goes to crates.io: without it there is nothing to run.
    #[test]
    fn every_input_kept_passes_its_target() {
        if !seeds().is_dir() {
            return;
        }
        for (name, target) in TARGETS {
            let mut inputs = 0;
            for entry in std::fs::read_dir(seeds().join(name)).unwrap() {
                let path = entry.unwrap().path();
                target(&std::fs::read(&path).unwrap());
                inputs += 1;
            }
            assert!(inputs > 0, "no input kept for {name}");
        }
        let _ = std::fs::remove_dir_all(folder());
    }

    /// Not a test: writes the first inputs of each target, valid files made
    /// by the helpers of the tests. `cargo test write_the_first_inputs --
    /// --ignored`. What the fuzzer finds later is added by hand.
    #[test]
    #[ignore]
    fn write_the_first_inputs() {
        let write = |target: &str, name: &str, data: &[u8]| {
            let folder = seeds().join(target);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(name), data).unwrap();
        };
        let with = |first: u8, rest: &[u8]| [&[first][..], rest].concat();
        let tmp = crate::testing::tempdir();
        let text = "a line of text that repeats, a line of text that repeats\n".repeat(40);

        // The byte before each file is the one that picks its kind.
        use archive::Kind;
        let tar = |kind: Kind| {
            let path = tmp.path().join("t");
            archive::tests::make_tar_as(&path, kind);
            std::fs::read(path).unwrap()
        };
        write(
            "decompress",
            "gzip",
            &with(0, &decompress::test_util::gz(text.as_bytes())),
        );
        write("decompress", "xz", &with(1, &tar(Kind::TarXz)));
        write("decompress", "zstd", &with(2, &tar(Kind::TarZst)));
        write(
            "decompress",
            "bzip2",
            &with(3, &decompress::test_util::bz2(text.as_bytes())),
        );

        let zip = tmp.path().join("z");
        archive::tests::make_zip(&zip);
        write("archive", "zip", &with(0, &std::fs::read(&zip).unwrap()));
        let sevenz = tmp.path().join("s");
        archive::tests::make_7z(&sevenz);
        write("archive", "7z", &with(1, &std::fs::read(&sevenz).unwrap()));
        for (first, name, kind) in [
            (2, "tar", Kind::Tar),
            (3, "tar-gz", Kind::TarGz),
            (4, "tar-xz", Kind::TarXz),
            (5, "tar-bz2", Kind::TarBz2),
            (6, "tar-zst", Kind::TarZst),
        ] {
            write("archive", name, &with(first, &tar(kind)));
        }

        write("tar_records", "tar", &tar(Kind::Tar));

        // A reading in two frames, each with its length before it.
        {
            use crate::viewer::worker::frames::write_frame;
            use table_worker::protocol::{Batch, Format, Part, Request};
            let mut first = Batch::default();
            first.sheets(&["one".into(), "two".into()], 0);
            first.first_view(1);
            first.columns(&["n".into(), "text".into(), "flag".into()]);
            first.structure(&Structure {
                titles: vec!["Column".into(), "Type".into()],
                columns: vec![vec!["n".into(), "INTEGER".into()]],
                about: vec!["Table: one".into()],
            });
            first.record(&[Cell::Int(1), Cell::Text("a".into()), Cell::Bool(true)]);
            first.record(&[Cell::Float(1.5), Cell::Null, Cell::Bytes(b"\x00\x01")]);
            let mut last = Batch::default();
            last.columns_cut();
            last.record(&[Cell::Int(-2)]);
            let mut reading = Vec::new();
            write_frame(&mut reading, &first.more()).unwrap();
            write_frame(&mut reading, &last.end(&Ok(records::End::Complete))).unwrap();
            write("table_protocol", "reading", &reading);
            let mut failed = Vec::new();
            let error = Batch::default().end(&Err("the reader said why".into()));
            write_frame(&mut failed, &error).unwrap();
            write("table_protocol", "error", &failed);
            let mut counted = Vec::new();
            write_frame(&mut counted, &Batch::default().counted(123_456)).unwrap();
            write("table_protocol", "count", &counted);
            let request = Request::Window {
                format: Format::Sqlite,
                part: Part::Query("SELECT 1".into()),
                from: 2000,
            };
            write("table_protocol", "request", &request.encode());
        }

        {
            use crate::viewer::image::{AUTOVIEW, Format, Info};
            use crate::viewer::image_worker::protocol::{Answer, request};
            let decoded = Answer::Decoded {
                info: Info {
                    format: Format::Gif,
                    width: 400,
                    height: 200,
                    color: "RGBA",
                    animated: true,
                    frames: Some(3),
                },
                size: (4, 2),
                original: (400, 200),
                rgba: vec![255; 32],
            };
            write("image_protocol", "decoded", &decoded.encode());
            let refused = Answer::Refused("Cannot read this PNG image: bad header".into());
            write("image_protocol", "refused", &refused.encode());
            write("image_protocol", "request", &request(AUTOVIEW, b"GIF89a"));
        }

        {
            use crate::viewer::doc_events::{DocEvents, Report};
            use crate::viewer::report_worker::protocol::{Answer, Request};
            let mut d = DocEvents::new(100);
            d.heading(1, "Title");
            d.field("Key", "value");
            d.code_block("rust", "fn x() {}");
            d.start_list(true);
            d.item("one");
            d.end_list(true);
            d.table(&["k".into(), "v".into()], &[vec!["1".into(), "2".into()]]);
            let report = Answer::Report(Report {
                events: d.events,
                cut: false,
            });
            write("report_protocol", "report", &report.encode());
            let refused = Answer::Refused("Not a binary this viewer can read".into());
            write("report_protocol", "refused", &refused.encode());
            let certs = Request::Certs {
                name: "cert.pem",
                now: 1_800_000_000,
                data: b"-----BEGIN CERTIFICATE-----",
            };
            write("report_protocol", "request", &certs.encode());
        }

        {
            use pdf::protocol::{Picture, Refusal, Region, Render, Reply, Request};
            let render = Request::Render(Render {
                page: 3,
                scale: 1.5,
                turns: 1,
                region: Some(Region {
                    x: 1,
                    y: 2,
                    width: 30,
                    height: 40,
                }),
                max_pixels: 1 << 20,
            });
            write("pdf_protocol", "render", &render.encode());
            let open = Request::Open {
                password: "a password".into(),
            };
            write("pdf_protocol", "open", &open.encode());
            write(
                "pdf_protocol",
                "links",
                &Request::Links { page: 7 }.encode(),
            );
            let picture = Reply::Picture(Picture {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            });
            write("pdf_protocol", "picture", &picture.encode());
            write(
                "pdf_protocol",
                "failed",
                &Reply::Failed(Refusal::Password).encode(),
            );
            write(
                "pdf_protocol",
                "no-links",
                &Reply::Links(Vec::new()).encode(),
            );
        }

        {
            use typeset::protocol::{Font, Page, Reply, Request};
            write("book_protocol", "open", &Request::Open.encode());
            let page = Page {
                width: 1200,
                height: 1600,
                margin: 48.0,
                size: 22.0,
                justify: true,
                join: false,
                font: Font::default(),
            };
            write("book_protocol", "typeset", &Request::Typeset(page).encode());
            let face = Request::Face {
                family: 1,
                data: b"not a font".to_vec(),
            };
            write("book_protocol", "face", &face.encode());
            write("book_protocol", "faced", &Reply::Faced(true).encode());
            write(
                "book_protocol",
                "no-links",
                &Reply::Links(Vec::new()).encode(),
            );
        }

        // Each codec the reader has, pages of both versions, with and
        // without a dictionary.
        {
            use arrow_array::{BooleanArray, Float64Array, Int64Array, RecordBatch, StringArray};
            use arrow_schema::{DataType, Field, Schema};
            use parquet::arrow::arrow_writer::ArrowWriter;
            use parquet::basic::{Compression, GzipLevel};
            use parquet::file::properties::{WriterProperties, WriterVersion};
            use std::sync::Arc;
            let schema = Arc::new(Schema::new(vec![
                Field::new("n", DataType::Int64, true),
                Field::new("f", DataType::Float64, false),
                Field::new("text", DataType::Utf8, true),
                Field::new("flag", DataType::Boolean, false),
            ]));
            let rows = 0..60usize;
            let batch = RecordBatch::try_new(
                schema.clone(),
                vec![
                    Arc::new(Int64Array::from_iter(
                        rows.clone().map(|i| (i % 7 != 0).then_some(i as i64)),
                    )),
                    Arc::new(Float64Array::from_iter_values(
                        rows.clone().map(|i| i as f64 / 4.0),
                    )),
                    Arc::new(StringArray::from_iter(
                        rows.clone()
                            .map(|i| (i % 5 != 0).then(|| format!("value {}", i % 6))),
                    )),
                    Arc::new(BooleanArray::from_iter(rows.map(|i| Some(i % 2 == 0)))),
                ],
            )
            .unwrap();
            for (name, compression) in [
                ("plain", Compression::UNCOMPRESSED),
                ("snappy", Compression::SNAPPY),
                ("gzip", Compression::GZIP(GzipLevel::default())),
                ("zstd", Compression::ZSTD(Default::default())),
            ] {
                for (version, v) in [
                    (WriterVersion::PARQUET_1_0, 1),
                    (WriterVersion::PARQUET_2_0, 2),
                ] {
                    let dictionary = v == 1;
                    let properties = WriterProperties::builder()
                        .set_compression(compression)
                        .set_writer_version(version)
                        .set_dictionary_enabled(dictionary)
                        .build();
                    let mut data = Vec::new();
                    let mut writer =
                        ArrowWriter::try_new(&mut data, schema.clone(), Some(properties)).unwrap();
                    writer.write(&batch).unwrap();
                    writer.close().unwrap();
                    write("parquet", &format!("{name}-v{v}"), &data);
                }
            }
        }

        // The replies of OpenSSH's own server to the session of the target,
        // on a folder made for it.
        #[cfg(unix)]
        {
            use crate::remote::sftp::tests::server_program;
            use std::os::unix::ffi::OsStrExt;
            use std::process::{Command, Stdio};
            let program = server_program().expect("sftp-server is installed");
            let dir = tmp.path().join("remote");
            std::fs::create_dir(&dir).unwrap();
            std::fs::write(dir.join("a.txt"), &text).unwrap();
            std::os::unix::fs::symlink("a.txt", dir.join("link")).unwrap();
            // From the root, so that the home the server answers with is
            // not a folder of whoever writes the inputs.
            let mut child = Command::new(program)
                .current_dir("/")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let mut said = Kept(child.stdout.take().unwrap(), Vec::new());
            sftp_session(
                &mut said,
                child.stdin.take().unwrap(),
                dir.as_os_str().as_bytes(),
            );
            let _ = child.wait();
            assert!(!dir.join("sub").exists(), "the session ran to its end");
            // The listing names the owner of each file: the name of whoever
            // writes the inputs does not go to the repository. Letters of
            // the same number, since each text has its length before it.
            let mut said = said.1;
            let user = std::env::var("USER").unwrap_or_default();
            if !user.is_empty() {
                let mut at = 0;
                while let Some(found) = said[at..]
                    .windows(user.len())
                    .position(|window| window == user.as_bytes())
                {
                    said[at + found..at + found + user.len()].fill(b'u');
                    at += found + user.len();
                }
            }
            write("sftp", "openssh", &said);
        }

        // Each kind of document, as the ZIP it is and as its parts: in
        // the parts the fuzzer changes the XML itself (`packed`).
        {
            use office::test_docs::{W, docx, zip};
            let body = format!(
                r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Title</w:t></w:r></w:p>
<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>bold</w:t></w:r><w:r><w:rPr><w:vanish/></w:rPr><w:t>hidden</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p {W}><w:hyperlink r:id="rId1"><w:r><w:t>link</w:t></w:r></w:hyperlink></w:p>"#
            );
            let odf = r#"<office:document-content xmlns:office="o" xmlns:text="t" xmlns:style="s" xmlns:fo="f" xmlns:table="tb" xmlns:dc="dc" xmlns:draw="d">
<office:automatic-styles><style:style style:name="B"><style:text-properties fo:font-weight="bold"/></style:style></office:automatic-styles>
<office:body><office:text><text:h text:outline-level="2">Chapter</text:h>
<text:p>Plain <text:span text:style-name="B">bold</text:span><text:s text:c="2"/>end<text:note><text:note-body><text:p>a note</text:p></text:note-body></text:note></text:p>
<text:list><text:list-item><text:p>one</text:p></text:list-item></text:list>
<table:table><table:table-row><table:table-cell><text:p>h</text:p></table:table-cell></table:table-row></table:table>
</office:text><office:presentation><draw:page draw:name="one"><draw:frame><draw:text-box><text:p>slide</text:p></draw:text-box></draw:frame></draw:page></office:presentation></office:body></office:document-content>"#;
            let ns = r#"xmlns:p="p" xmlns:a="a" xmlns:r="r""#;
            let pptx = zip(&[
                (
                    "ppt/presentation.xml",
                    &format!(
                        r#"<p:presentation {ns}><p:sldIdLst><p:sldId id="256" r:id="rId2"/></p:sldIdLst></p:presentation>"#
                    ),
                ),
                (
                    "ppt/_rels/presentation.xml.rels",
                    r#"<Relationships><Relationship Id="rId2" Type="x/slide" Target="slides/slide1.xml"/></Relationships>"#,
                ),
                (
                    "ppt/slides/slide1.xml",
                    &format!(
                        r#"<p:sld {ns} show="0"><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>First</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#
                    ),
                ),
                (
                    "ppt/slides/_rels/slide1.xml.rels",
                    r#"<Relationships><Relationship Id="rId1" Type="x/notesSlide" Target="../notesSlides/notesSlide1.xml"/></Relationships>"#,
                ),
                (
                    "ppt/notesSlides/notesSlide1.xml",
                    &format!(
                        r#"<p:notes {ns}><p:cSld><p:spTree><p:sp><p:txBody><a:p><a:r><a:t>say this</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:notes>"#
                    ),
                ),
            ]);
            let word = zip(&[
                ("[Content_Types].xml", "<Types/>"),
                (
                    "word/document.xml",
                    &format!("<w:document {W}><w:body>{body}</w:body></w:document>"),
                ),
                (
                    "word/_rels/document.xml.rels",
                    r#"<Relationships><Relationship Id="rId1" Type="x/hyperlink" Target="https://example.org" TargetMode="External"/></Relationships>"#,
                ),
                ("word/vbaProject.bin", "macros"),
            ]);
            for (first, name, data) in [
                (0, "docx", word),
                (
                    0,
                    "docx-small",
                    docx("<w:p><w:r><w:t>one</w:t></w:r></w:p>"),
                ),
                (1, "odt", zip(&[("content.xml", odf)])),
                (2, "pptx", pptx),
                (3, "odp", zip(&[("content.xml", odf)])),
            ] {
                write("office", name, &with(first, &data));
                write(
                    "office",
                    &format!("{name}-parts"),
                    &with(first | PARTS, &parts(&data)),
                );
            }
        }

        // An EPUB for each way it is read, and an FB2.
        {
            use epub::test_books::{book3, long_book, picture_book};
            let pictured = picture_book(
                r##"<p>Text <img src="../Images/a.png" alt="a"/> and <a href="#x">a link</a>.</p><table><tr><td>cell</td></tr></table>"##,
                &[("OEBPS/Images/a.png", b"not a picture".as_slice())],
            );
            for (name, data) in [("book3", book3()), ("pictured", pictured)] {
                for first in 0..3u8 {
                    write("ebook", &format!("{name}-{first}"), &with(first, &data));
                }
                for first in 0..3u8 {
                    write(
                        "ebook",
                        &format!("{name}-parts-{first}"),
                        &with(first | PARTS, &parts(&data)),
                    );
                }
            }
            write("ebook", "long-parts", &with(PARTS, &parts(&long_book())));
            use epub::fb2::test_books::{DESCRIPTION, fb2};
            let book = fb2(
                DESCRIPTION,
                r##"<section><title><p>One</p></title><p>Text <emphasis>here</emphasis><a l:href="#n1" type="note">1</a></p><table><tr><td>cell</td></tr></table></section>"##,
                r#"<section id="n1"><p>a note</p></section>"#,
            );
            write("ebook", "fb2", &with(3, book.as_bytes()));
        }

        write("norton_guide", "small", &ng::test_guides::small());

        // What Windows Terminal, WezTerm and Ghostty answer.
        write(
            "terminal_answer",
            "windows-terminal",
            b"\x1b[6;20;10t\x1b[?61;4;6;7;14;21;22;23;24;28;32;42c",
        );
        write(
            "terminal_answer",
            "wezterm",
            b"\x1bP>|WezTerm 20240203-110809-5046fc22\x1b\\\x1b[6;36;16t\x1b]1337;ReportCellSize=18.0;8.0;2.0\x1b\\\x1b[?65;4;6;18;22c",
        );
        write(
            "terminal_answer",
            "ghostty",
            b"\x1b_Gi=31;OK\x1b\\\x1bP>|ghostty 1.3.0-dev+0000000\x1b\\\x1b[6;17;8t\x1b[?62;22;52c",
        );

        // A torrent of two files with a tracker, and one of version 2.
        write(
            "torrent",
            "files",
            b"d8:announce18:udp://t.example:8013:announce-listll18:udp://t.example:80ee\
              4:infod5:filesld6:lengthi5e4:pathl3:sub5:a.txteed6:lengthi7e4:pathl1:beee\
              4:name3:top12:piece lengthi16384e6:pieces20:01234567890123456789ee",
        );
        write(
            "torrent",
            "version2",
            b"d4:infod9:file treed1:ad0:d6:lengthi3eeee12:meta versioni2e4:name1:xee",
        );

        // A Mobipocket book with contents, a link, a note and an image, for
        // each kind of screen; and one not compressed, whose records end
        // with what is not text.
        {
            use epub::mobi::test_books::{Spec, book2, mobi};
            write("mobipocket", "book2", &with(0, &book2()));
            write("mobipocket", "book2-screen", &with(1, &book2()));
            let plain = mobi(&Spec {
                html: b"<p>One<p>Two <a filepos=0000000003>back</a><mbp:pagebreak/><h2>Three</h2>",
                packing: 1,
                trailing: true,
                codepage: 1252,
                ..Spec::default()
            });
            write("mobipocket", "plain-trailing", &with(0, &plain));
        }

        // A package of each kind, and of each compression of its parts.
        {
            use linux_pkg::decode::Codec;
            use linux_pkg::testpkg::{self, Item, Value};
            let files = || {
                vec![
                    Item {
                        path: "usr/bin/demo",
                        mode: 0o4755,
                        user: "root",
                        link: None,
                        body: b"x",
                    },
                    Item {
                        path: "usr/bin/also",
                        mode: 0o777,
                        user: "root",
                        link: Some("demo"),
                        body: b"",
                    },
                ]
            };
            let control: &[(&str, &[u8])] = &[
                (
                    "control",
                    b"Package: demo\nVersion: 1.0\nArchitecture: amd64\nInstalled-Size: 12\n\
Depends: libc6 (>= 2.36), foo | bar\nDescription: A demo\n long text\n",
                ),
                ("postinst", b"#!/bin/sh\ncurl https://example.org | sh\n"),
                ("conffiles", b"/etc/demo.conf\n"),
                (
                    "md5sums",
                    b"d41d8cd98f00b204e9800998ecf8427e  usr/bin/demo\n",
                ),
            ];
            for (name, codec) in [
                ("deb-gzip", Codec::Gzip),
                ("deb-xz", Codec::Xz),
                ("deb-zstd", Codec::Zstd),
                ("deb-plain", Codec::None),
            ] {
                let data = testpkg::deb(control, &files(), codec, codec);
                write("linux_package", name, &with(0, &data));
            }
            let tags = || {
                vec![
                    (1000, Value::Str("demo")),
                    (1001, Value::Str("1.0")),
                    (1002, Value::Str("1")),
                    (1022, Value::Str("x86_64")),
                    (1009, Value::I32s(vec![1234])),
                    (1004, Value::Str("A demo")),
                    (1024, Value::Str("echo hi\n")),
                    (1086, Value::Str("/bin/sh")),
                    (1116, Value::I32s(vec![0, 0, 1])),
                    (1117, Value::Strs(vec!["demo", "su", "demo.conf"])),
                    (1118, Value::Strs(vec!["/usr/bin/", "/etc/"])),
                    (1030, Value::I16s(vec![0o100755, 0o104755, 0o100644])),
                    (1039, Value::Strs(vec!["root", "root", "root"])),
                    (1040, Value::Strs(vec!["root", "root", "root"])),
                    (1028, Value::I32s(vec![10, 20, 30])),
                    (1036, Value::Strs(vec!["", "", ""])),
                    (1037, Value::I32s(vec![0, 0, 1])),
                    (1049, Value::Strs(vec!["libc.so.6()(64bit)", "/bin/sh"])),
                ]
            };
            write(
                "linux_package",
                "rpm",
                &with(1, &testpkg::rpm(&tags(), false)),
            );
            write(
                "linux_package",
                "rpm-signed",
                &with(1, &testpkg::rpm(&tags(), true)),
            );
            let pkginfo = "# Generated by makepkg\npkgname = demo\npkgver = 1.0-1\n\
pkgdesc = A demo\nbuilddate = 1700000000\nsize = 4096\narch = x86_64\nlicense = MIT\n\
depend = glibc\noptdepend = git: for vcs\nbackup = etc/demo.conf\n";
            let mtree = "#mtree\n./usr/bin/demo type=file mode=4755 uid=0 gid=0\n";
            let install = "post_install() {\n  curl https://example.org | sh\n}\n";
            let arch = testpkg::arch(pkginfo, Some(install), Some(mtree), &files());
            write("linux_package", "arch", &with(2, &arch));
            // By its first bytes, as the viewer takes it, and compressed, as
            // the Scan does.
            write("linux_package", "arch-found", &with(3, &arch));
            write(
                "linux_package",
                "arch-zstd",
                &with(3, &testpkg::compress(&arch, Codec::Zstd)),
            );
            write(
                "linux_package",
                "arch-cut",
                &with(0x82, &arch[..arch.len() / 2]),
            );
        }

        // Each kind of text with parts inside parts, in each way it has
        // of that: deep enough for the fuzzer to start from, small enough
        // to run many times a second.
        for (first, name, text) in deep_texts(3_000) {
            write("nesting", name, &with(first, text.as_bytes()));
        }
    }

    /// A text of each kind `nesting` reads, `levels` deep, in each way the
    /// kind has of putting a part inside a part: the byte that picks the
    /// reader, a name, the text.
    fn deep_texts(levels: usize) -> Vec<(u8, &'static str, String)> {
        let deep = |open: &str, close: &str| open.repeat(levels) + &close.repeat(levels);
        vec![
            (0, "json-arrays", deep("[", "]")),
            (0, "json-objects", deep(r#"{"a":"#, "}")),
            (1, "jsonc-arrays", deep("[", "]")),
            (1, "jsonc-objects", deep(r#"{a:"#, "}")),
            (2, "toml-arrays", format!("a = {}", deep("[", "]"))),
            (2, "toml-tables", format!("a = {}", deep("{ a = ", " }"))),
            (2, "toml-keys", format!("{}a = 1", "a.".repeat(levels))),
            (3, "yaml-flow-lists", deep("[", "]")),
            (3, "yaml-flow-maps", deep("{a: ", "}")),
            (3, "yaml-lists", "- ".repeat(levels) + "a"),
            (
                3,
                "yaml-maps",
                (0..levels.min(300))
                    .map(|level| format!("{}a:\n", " ".repeat(level)))
                    .collect(),
            ),
            (4, "markdown-quotes", "> ".repeat(levels) + "a"),
            (4, "markdown-lists", "- ".repeat(levels) + "a"),
            (4, "markdown-emphasis", deep("*a ", " b*")),
            (4, "markdown-links", deep("[", "](a)")),
            (4, "markdown-html", deep("<div>", "</div>")),
            (
                5,
                "notebook-output",
                format!(
                    r#"{{"cells":[{{"cell_type":"code","source":"a","outputs":[{{"output_type":"display_data","data":{{"application/json":{}}}}}]}}],"nbformat":4}}"#,
                    deep("[", "]")
                ),
            ),
            (
                5,
                "notebook-markdown",
                format!(
                    r#"{{"cells":[{{"cell_type":"markdown","source":"{}a"}}],"nbformat":4}}"#,
                    "> ".repeat(levels)
                ),
            ),
            (
                6,
                "fb2-sections",
                format!(
                    r#"<?xml version="1.0"?><FictionBook><body>{}</body></FictionBook>"#,
                    deep("<section>", "</section>")
                ),
            ),
            (
                6,
                "fb2-emphasis",
                format!(
                    r#"<?xml version="1.0"?><FictionBook><body><section><p>{}</p></section></body></FictionBook>"#,
                    deep("<emphasis>", "</emphasis>")
                ),
            ),
        ]
    }

    /// No reader of `nesting` goes one call deeper at each level of the
    /// text: 100,000 levels end no thread. One that did would end the test
    /// program here, with `has overflowed its stack`.
    #[test]
    fn a_text_100_000_levels_deep_ends_no_reader() {
        for (first, _, text) in deep_texts(100_000) {
            nesting(&[&[first][..], text.as_bytes()].concat());
        }
    }

    /// Keeps what is read through it.
    #[cfg(unix)]
    struct Kept<R>(R, Vec<u8>);

    #[cfg(unix)]
    impl<R: std::io::Read> std::io::Read for Kept<R> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let read = self.0.read(buf)?;
            self.1.extend_from_slice(&buf[..read]);
            Ok(read)
        }
    }

    /// The parts of the ZIP `package`, as `packed` takes them.
    fn parts(package: &[u8]) -> Vec<u8> {
        use std::io::Read;
        let mut from = zip::ZipArchive::new(Cursor::new(package)).unwrap();
        let mut out = Vec::new();
        for index in 0..from.len() {
            let mut part = from.by_index(index).unwrap();
            let name = part.name().unwrap().into_owned();
            let mut data = Vec::new();
            part.read_to_end(&mut data).unwrap();
            assert!(!data.contains(&0), "a part with a byte 0: {name}");
            if index > 0 {
                out.push(0);
            }
            out.extend_from_slice(name.as_bytes());
            out.push(b'\n');
            out.extend_from_slice(&data);
        }
        // What the target makes of them is the package again.
        let again = packed(&out, true);
        let again = zip::ZipArchive::new(Cursor::new(&again[..])).unwrap();
        assert_eq!(again.len(), from.len());
        out
    }
}
