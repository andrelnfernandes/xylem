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

PDF, SQLite, Parquet, spreadsheets, images, certificates, keys and
executables get more than that: each file is read in a separate process,
which reads that one file, or is sent its bytes and opens none, and holds
nothing else.

**SQLite and Parquet** are read by libraries in C (SQLite itself, and zstd for
Parquet pages compressed with it). Where their process is shut in by the
seccomp filter (Linux on x86_64 and aarch64), Autoview reads them too, with
256 MiB of memory and 100 ms. Xylem asks the kernel once what it enforces,
and does not go by the name of the system. On the other systems, on Linux on
another architecture or where the kernel refuses the filter, and with
`sandbox = false`, they run only when you open such a file with `V` or read
it in a Batch, never in Autoview. A database is opened
read-only and in SQLite's defensive mode, with extensions off and
`trusted_schema` off. An authorizer refuses everything but reading, before
the statement runs: no `ATTACH`, no `PRAGMA` other than the ones that
describe the schema, no `load_extension`, whether the statement was typed or
is a view stored in the file. SQLite's own ceilings are lowered: 1 MiB of
SQL, 256 MiB for a value or a row, 250 levels of nesting in an expression,
1000 bytes in a `LIKE` or `GLOB` pattern, and no attached database.

A database is opened as a file that does not change (`immutable=1`): SQLite
opens the database file and no other, takes no lock, and creates nothing
beside it. Changes that are still in a `-wal` file are not shown, and the
title of the table says so; a database that another program is writing at
that moment can be read half changed, or fail to read.

**`.ods` and `.xls`** are read in Rust, but their reader builds the whole
sheet in memory before it gives a row, and an `.ods` of a few hundred bytes
can declare a row repeated a million times: up to 100 million cells, about
3 GiB. In the process that reading ends at the memory ceiling of 2 GiB, and
Esc or the time limit ends it at any point. Autoview reads them where it
reads SQLite and Parquet. `.xlsx` and `.xlsb` are read a row at a time, by
the same process, and Autoview reads them on every system.

What the system enforces on these processes differs:

| | Memory ceiling | Time limit, and Esc | No files, network or other processes |
|---|---|---|---|
| Linux | `RLIMIT_AS` | yes | Landlock and seccomp |
| Windows | Job Object | yes | no |
| macOS | a watch on resident memory, every 20 ms | yes | no |
| FreeBSD | `RLIMIT_AS` | yes | no |

On Linux the process gives up every right on files (Landlock; on kernels
from 6.7 TCP too, and from 6.12 signals and abstract Unix sockets to other
processes) before it reads a byte of the file, and a seccomp filter kills it
on any system call its reader does not make. On the other systems a file
that took over that process could do what your user can. `sandbox = false`
in the configuration file (`pdf_sandbox` before, still read) turns the Linux
confinement off, for all of them.

The filter of the process that reads tables lets `statx` and `newfstatat`
through when asked about an open descriptor. It cannot see whether a path
was given as well: a process taken over could learn that a file exists, and
its size, without opening or reading it.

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
