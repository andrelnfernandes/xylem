# Fuzzing

Xylem reads files and answers it does not trust. Its tests of properties
(`proptest!`) build inputs from a structure; the targets here give libFuzzer
the reader and let it change the bytes by what code they reach.

## The targets

Each target is one line in `fuzz_targets/` that calls a function of
`src/fuzz.rs`, where the limits and the assertions are.

| Target | What it reads | What fails it, besides a panic |
|---|---|---|
| `decompress` | `.gz`, `.xz`, `.zst`, `.bz2`: the first byte picks which | more output than the limit |
| `archive` | ZIP, 7z, TAR and its compressed kinds (first byte): lists, then extracts the first 3 files | an entry whose path is not only names; more extracted than the limit |
| `table_protocol` | the frames the viewer reads from `xy --table-worker` | more columns, or cells in a record, than `MAX_COLS` |
| `pdf_protocol` | requests and replies of `xy --pdf-worker` | |
| `book_protocol` | requests and replies of `xy --book-worker` | |
| `image_protocol` | the request and the answer of `xy --image-worker` | a picture with a side over what was asked, or pixels that are not as many as its size |
| `report_protocol` | the request and the answer of `xy --report-worker`, the answer laid out as a document | |
| `parquet` | a Parquet file, as the table process reads it | more columns, or cells in a record, than `MAX_COLS` |
| `sftp` | the replies of an SFTP server to one session that makes every request the program makes | a name in a listing that is not one name (`..`, or with a `/`) |
| `office` | `.docx`, `.odt`, `.pptx`, `.odp` (first byte), as a ZIP or as its parts: as the viewer shows it, and what the Scan says | |
| `ebook` | an EPUB as text, with and without pictures, an EPUB as the process that sets pages takes it, an FB2 (first byte), as a ZIP or as its parts | more style sheets or fonts taken than the most |
| `norton_guide` | a Norton Guide: read whole, then made the document shown | |
| `linux_package` | `.deb`, `.rpm`, Arch (first byte, whose high bit says the bytes are only the start): the head, the report, the list of files, the Scan | |
| `nesting` | JSON, JSON with comments, TOML, YAML, Markdown, a notebook, an FB2 (first byte), each in a thread with a stack of 2 MiB | a stack that overflows |
| `torrent` | a `.torrent` file: walked token by token, then made the document shown | |
| `mobipocket` | a Mobipocket book (`.mobi`, `.azw`, `.prc`), with and without a screen that draws pictures (first byte): read as a book, then its first records asked for as images | |
| `tar_records` | a TAR read record by record as bytes, as Add copies an archive that exists (`src/archive/tar_records.rs`) | a copy that does not read back as the same records |
| `terminal_answer` | what a terminal answers when asked for its graphics (`src/graphics/probe.rs`) | a size of a cell or a name outside its ceiling, or a way to draw the terminal did not say it has |

A reader gets 5 s (`TIME` in `src/fuzz.rs`) and the targets run with
`-timeout=20`: an input that takes 20 s is one whose reader did not stop when
its time was up.

`office` and `ebook` read ZIP packages, and a ZIP holds the CRC of each
part: a byte the fuzzer changes inside a part of a real ZIP makes the reader
drop that part, and nothing past the ZIP is reached. So their first byte
also says (bit `0x80`) whether the rest is the ZIP or its parts, each ended
by a byte 0 and with its name as its first line, which the target stores in
a ZIP of its own (`packed` in `src/fuzz.rs`). The inputs kept come in both
forms: in the parts the fuzzer changes the XML itself.

`nesting` looks for a reader that goes one call deeper at each level of its
text. No `catch_unwind` holds a stack that overflows: it ends the program.
The inputs kept are 3,000 levels deep, and the target runs with
`-max_len=262144`, so that the fuzzer can make them deeper. A test
(`a_text_100_000_levels_deep_ends_no_reader`) reads the same texts 100,000
levels deep at every `cargo test`.

## Running one

It needs a nightly compiler and `cargo-fuzz`:

```bash
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked --version 0.13.2
```

From the root of the repository, five minutes of one target:

```bash
ASAN_OPTIONS=allocator_may_return_null=1 cargo +nightly fuzz run decompress fuzz/corpus/decompress fuzz/seeds/decompress -- -max_total_time=300 -timeout=20
```

`allocator_may_return_null=1` makes the sanitizer refuse an allocation that
is too large, as the system does, where it would stop the run by itself.
What the reader does next is what counts, and it depends on where the
program runs that reader:

- In the main process (`decompress`, `archive`, the protocols), a refused
  allocation ends Xylem: the target fails.
- In a process apart with a ceiling on its memory (`parquet`), it ends that
  process and the viewer says `it ran out of memory`: the target goes on
  (`contained` in `src/fuzz.rs`). So does it after a panic raised outside
  Xylem's own files, which that process catches and gives as an error. A
  panic raised in Xylem's files, memory really taken past libFuzzer's
  `-rss_limit_mb` and what the sanitizer finds still fail it.

The first folder (`fuzz/corpus/`, not in git) is where the fuzzer keeps the
inputs that reached new code; the second is only read. The job on GitHub
keeps the first between its runs, in a cache of each target: a run starts
from what the ones before found. After its five minutes it runs `cargo fuzz
cmin`, which leaves only the inputs that each reach code no other does, and
saves that. GitHub removes a cache nobody read for 7 days, so the job runs
twice a week; a cache that was removed costs nothing but the time to find
those inputs again. The targets that need
a file on disk (`archive`, `parquet`) write it under `~/.cache/xt-dev/fuzz/`,
or under `XY_FUZZ_TMP`.

## The inputs kept

`fuzz/seeds/<target>/` holds small valid files, written by
`cargo test write_the_first_inputs -- --ignored`, and the inputs that once
failed. The input of `sftp` is what OpenSSH's `sftp-server` answered to the
session of the target, so writing the inputs needs it installed. `cargo test` runs every target over every file there
(`every_input_kept_passes_its_target`), with the stable compiler, so a fixed
failure stays fixed and `src/fuzz.rs` keeps building between runs of the
fuzzer.

## What is known and not fixed here

`fuzz/known/<target>/` holds inputs that fail in code that is not Xylem's,
kept until that code is fixed. `cargo test` does not run the targets over
them: in a test they would end the test program.

- `parquet/delta-byte-array-count` (1.7 KB): a page in `DELTA_BYTE_ARRAY`
  whose header says it holds about 2^56 values. `DeltaByteArrayDecoder::new` in the
  `parquet` crate (60.2.0) allocates a vector of that many lengths before it
  reads one: 274,719,577,244,434,216 bytes asked. In Xylem the table process
  dies of it and the viewer goes on
  (`a_page_that_asks_for_petabytes_ends_the_process_alone` in
  `src/viewer/table_worker/client.rs`).

- `parquet/delta-byte-array-offset` (1.9 KB): in the same function, the
  lengths of the prefixes end past the end of the page, and the slice taken
  from there panics in the `bytes` crate (`range start must not be greater
  than end: 1102 <= 110`). The reading ends with an error.
- `parquet/dictionary-page-missing` (1.4 KB): a page of data says its values
  are in a dictionary and the column has no dictionary page:
  `expect("Decoder for dict should have been set")` in
  `parquet/src/column/reader/decoder.rs`. The reading ends with an error
  (`a_page_with_no_dictionary_ends_the_reading_with_an_error`).

## When a target fails

libFuzzer writes the input to `fuzz/artifacts/<target>/` and prints how to
run it again. The weekly job (`.github/workflows/fuzz.yml`) uploads that
folder.

1. Run it again: `cargo +nightly fuzz run <target> fuzz/artifacts/<target>/<file>`.
2. Make it small: `cargo +nightly fuzz tmin <target> fuzz/artifacts/<target>/<file>`.
3. Fix the reader.
4. Copy the small input to `fuzz/seeds/<target>/`, under a name that says
   what it is. It is a test from then on.

## Adding a target

A function in `src/fuzz.rs` and its line in `TARGETS` there, a file in
`fuzz_targets/`, a `[[bin]]` in `fuzz/Cargo.toml`, at least one input in
`fuzz/seeds/<name>/`, and the name in the matrix of
`.github/workflows/fuzz.yml`.
