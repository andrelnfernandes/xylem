# Security

## Reporting a vulnerability

Report it privately through
[GitHub Security Advisories](https://github.com/andrelnfernandes/xylem/security/advisories/new),
not in a public issue. A file that shows the problem helps most, with the
version (`xy --version`), the system and the terminal.

A security fix is released as a patch version (`0.x.1`) as soon as it is
ready; it does not wait for the next release. Only the latest release gets
fixes.

## What is a vulnerability here

Xylem should never crash, hang, run code, write outside the destination or
exhaust memory because of what a file contains or how it is named. Files,
archives, the names and answers a remote server sends, and Git repositories
are all treated as hostile. Any case where one of them does one of those
things is a vulnerability, and so is a control or bidirectional character of
a file reaching the terminal.

What Xylem does about it, and what you can turn off to expose less, is in the
[README](README.md#security-hostile-files).

Not vulnerabilities: what a program does with a file you hand it with `E`, `O`
or `X`, and what a command typed in the built-in terminal does.

## What limits a reader

Most formats are read by parsers in Rust, inside the main process, each with
a ceiling on what it reads, on what it decompresses and on its time. A panic
in one of them is caught and shown as an error.

Two kinds of reader get more than that:

**SQLite and Parquet** are read by libraries in C (SQLite itself, and zstd for
Parquet pages compressed with it), inside the main process. They run only
when you open such a file with `V`, never in Autoview. A database is opened
read-only and in SQLite's defensive mode, with extensions off and
`trusted_schema` off. An authorizer refuses everything but reading, before
the statement runs: no `ATTACH`, no `PRAGMA` other than the ones that
describe the schema, no `load_extension`, whether the statement was typed or
is a view stored in the file. SQLite's own ceilings are lowered: 1 MiB of
SQL, 256 MiB for a value or a row, 250 levels of nesting in an expression,
1000 bytes in a `LIKE` or `GLOB` pattern, and no attached database.

**PDF** is read in a separate process, which reads one file and holds nothing
else. What the system enforces on that process differs:

| | Memory ceiling | Time limit, and Esc | No files, network or other processes |
|---|---|---|---|
| Linux | `RLIMIT_AS` | yes | Landlock and seccomp |
| Windows | Job Object | yes | no |
| macOS | a watch on resident memory, every 20 ms | yes | no |
| FreeBSD | `RLIMIT_AS` | yes | no |

On Linux the process gives up every right on files (Landlock; on kernels
from 6.7 TCP too, and from 6.12 signals and abstract Unix sockets to other
processes) before it reads a byte of the PDF, and a seccomp filter kills it
on any system call the reader does not make. On the other systems a PDF that
took over that process could do what your user can. `pdf_sandbox = false`
turns the Linux confinement off.

## Checking a download

Each file of a release has a `.sha256` next to it. Releases after 0.11.0 also
carry an attestation, signed through GitHub, that the file was built by the
release workflow of this repository from the tagged commit:

```
gh attestation verify xy-v0.12.0-x86_64-unknown-linux-musl.tar.gz --repo andrelnfernandes/xylem
```

## Dependencies

[`deny.toml`](deny.toml) is checked in CI on every push and once a week
(`cargo deny check`): advisories of the RustSec database, licenses, and that
every crate comes from crates.io. The actions of the workflows are pinned by
commit.

The code in C in the binary is SQLite (`libsqlite3-sys`) and zstd
(`zstd-sys`). `cargo tree | grep -- -sys` lists them, with the bindings to
system libraries.
