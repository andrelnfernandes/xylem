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

/// A target: the name of its folder of inputs, and its function.
#[cfg(test)]
type Target = (&'static str, fn(&[u8]));

/// The targets.
#[cfg(test)]
const TARGETS: [Target; 6] = [
    ("decompress", decompress),
    ("archive", archive),
    ("table_protocol", table_protocol),
    ("pdf_protocol", pdf_protocol),
    ("book_protocol", book_protocol),
    ("parquet", parquet),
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
    }
}
