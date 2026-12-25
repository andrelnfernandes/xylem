# Edit, eXecute and Batch

## Edit (E)

Opens the file in the editor: the one set on page 1 of the
[configuration](configuration.md), or else `$VISUAL`, `$EDITOR`, Debian and
Ubuntu's `editor`, or `vi`.

By default, the editor opens **inside Xylem's frame** (`editor_in_frame = true`
on page 1 of **F12**) and uses **Xylem's color theme** (`editor_theme = true`),
including syntax and UI colors matching the active theme when the editor is
`vi`, `vim` or `nvim`. Set `editor_in_frame = false` to hand the whole terminal
over to the editor instead, or `editor_theme = false` to keep the editor's own
color scheme.

**On a remote machine**, `E` on a file of a remote window (SSH or
`docker://`) downloads a copy, opens the editor on it and, when the editor
closes, rewrites the file on the server. The editor must wait for you to close
the file (`code --wait`). Files up to 1 MiB. All of it is in [Remote machines](remote.md#editing-a-file-on-the-remote-machine).

### Binary files and editors by file type

A text editor only mangles an image or a program, so `E` never opens **binary
files** (those with a null byte near the start, which the viewer shows in hex)
in the text editor.

`E` on a binary file says so and opens nothing, unless **Edit binary files with
E** is turned on (`edit_binary = true`, key **I** on page 1 of **F12**). It is
off until you turn it on, since 0.12.0. With it on, `E` opens binary files in a
hex/binary editor:

1. A matching pattern in `[editors]` (if any), or
2. The **Binary editor** set on page 1 of **F12** (`binary_editor`, key **J**) or
   `binary` in `[editors]`, or
3. If left empty, the first terminal hex editor found on `PATH`:
   - **Linux**: `hexedit`, `heh`, `bvi`, `dhex`
   - **Windows**: `heh` (`winget install ndd7xv.heh`), `hexedit`, `bvi`

**Take care: this edits the bytes of the file.** A hex editor has no undo
that Xylem knows of, no check of what the file is and no copy kept: one byte
typed over another in a program, an image, a database or an archive can leave
it unreadable, and Oops does not bring it back. Because the editor opens
inside Xylem's frame, in Xylem's colors, it is easy to take it for the viewer
in hex (`H`), which only shows the bytes. They are told apart by the frame,
which says it is an external program, and by the keys at the bottom, which are
the editor's.

- To look at the bytes, use the viewer: `V` and then `H`, with the data
  inspector (`I`). Nothing is written.
- Before editing, copy the file (`C`).
- That is why it comes turned off. If you turned it on for one file, turn it
  off again: key **I** on page 1 of **F12**, or `edit_binary = false`.

Terminal hex editors run the same way as the text editor: **inside Xylem's
frame** by default (`editor_in_frame = true`) and with **Xylem's color theme**
(`editor_theme = true`). For a graphical hex editor (`ImHex`, `GHex`, `Okteta`
on Linux; `ImHex`, `HxD` on Windows) that you want to leave running in its own
window, add `&` at the end of the command (for example, `imhex %f &` or
`ghex %f &`): Xylem launches it directly without opening the terminal frame.

The frame says it is an external program and how to leave the usual ones. It has all the keys, and **Esc** may not close it: in `hexedit`, **Ctrl+X** saves and quits, and **Ctrl+C** quits without saving. After **Esc**, `hexedit` waits for another key and may say `Unknown command`: press **Space** and repeat.

To give specific file types an editor of their own, list them in the `[editors]`
table of `config.toml`:

```toml
[editors]
"*.png *.jpg *.jpeg *.gif" = "gimp %f &"
"*.md" = "typora %f &"
"*.svg" = ""            # empty: the usual editor, even though it matched
binary = "hexedit"      # fallback for any other binary file
```

Each key is a list of name patterns, as in [Filespec](filespec.md) (case does
not matter); each value a command line, with `%f` for the file (or else the
file goes at the end). The first key that matches wins, in the file's order.
`binary` is for the binary files that no pattern took when `binary_editor` is
empty; the other files open in the usual text editor.

Xylem has no hex editor of its own. It runs the one you have installed inside
its frame, with its color theme, once `edit_binary` on page 1 of **F12** is
turned on.

## eXecute (X)

Asks for a command line and runs it with `sh` in the current directory. In it:

| | |
|---|---|
| `%f` | the file under the cursor |
| `%t` | the tagged files |
| `%d` | the current directory |
| `%%` | a literal `%` |

All of them come out already quoted: `tar czf backup.tgz %t`. At the end,
Xylem waits for Enter so you can read the output, and the open directories are
reread. A command starting with `@` is not kept in the history (with
`history_skip_at`).

In a remote window the line runs on the remote machine, in the window's
folder: see [Running a command on the remote machine](remote.md#running-a-command-on-the-remote-machine).

For long sessions, the [built-in terminal](terminal.md) (Alt+X) is often
handier.

## Batch (Ctrl+B)

Asks for the name of the file to create (F2 [picks the folder](picker.md)) and
then a line mask, and writes one line per tagged file. Parameters:

| | |
|---|---|
| `%f` | path |
| `%d` | directory |
| `%n` | name |
| `%b` | name without extension |
| `%e` | extension |
| `%s` | size |

In lowercase they come out quoted, safe for the shell (`convert %f %b.png`); in
uppercase, as plain text, for lists (`%N;%S`). A `.sh` file gets `#!/bin/sh`
and execute permission (run it with `X`). An existing file is not overwritten.

## Batch in the viewer

With a table or text open in the [viewer](viewer.md), **Ctrl+B** writes one line per record, from the whole file: past the 50,000 rows of the screen, with values whole and exactly as in the file. It respects the filter in use (the SQL filter on a table, the [line filter](filter.md) on text). A table is read again when it runs; text comes as the viewer read it, up to the size limit, and the preview warns when that is not all of the file. It asks for the file, then the mask, and shows the first lines before writing: **Enter** writes, **Esc** gives up. While writing, Esc cancels and removes the incomplete file. An existing file is not overwritten.

While you type the mask, a box above it shows a mask that works on this file, its fields and the templates you have, each with the first sentence of its opening comment (`%%#`). **↑↓** choose a template, **F3** shows it whole before you use it and **PgUp** opens the [history](#history). The description was written by whoever wrote the template: read a template from someone else with F3 before using it. A mistake in the mask keeps the prompt open with what you typed and says what is wrong.

| Field | Value |
|---|---|
| `%{name}` `%{A}` `%{2}` | a column of a table, by name, letter or position |
| `%{line}` | the whole line of text, with its tabs |
| `%{ip}` `%{1}` `%{0}` | a group of the line filter's regular expression, by name or number; 0 is all it matched |
| `%{#}` | the record's number among those written: 1, 2, 3... |
| `%{#line}` | the line's number in the file (text only) |
| `%{#path}` `%{#dir}` `%{#name}` `%{#base}` `%{#ext}` `%{#size}` | the open file, with an escape like any field; `%N` and the others above have none, so prefer these in a page or a script |
| `%{$NAME}` | a variable of the environment, such as `%{$PATH}`, as it is now; the preview lists those read, and one that does not exist is an error |
| `%{#date}` `%{#time}` `%{#datetime}` `%{#utc}` | now, local (`#datetime` with its time zone) or UTC: the same in all records |
| `%{#year}` `%{#month}` `%{#day}` `%{#weekday}` `%{#weekday_name}` `%{#epoch}` | parts of it: weekday 1 is Monday, the name is in English, epoch in seconds since 1970 |
| `%{#user}` `%{#host}` `%{#template}` `%{#output}` | who generates it, on which machine, with which template, and the file written |
| `%f %d %n %b %e %s` | the open file, as in Batch above |
| `%%` | a `%` |

A field that does not exist is an error in the preview, never an empty value. Since a preview looks at 1,000 records at most, a JSON Lines key that only appears after them counts as not existing.

The values come from a file that may be hostile and may go into something you run, so each field has an escape. Name it after the field: `curl "https://api/x?id=%{id:url}"`.

| Escape | For | Default for |
|---|---|---|
| `:sh` | one quoted argument of a shell command | `.sh` `.bash` `.zsh` |
| `:url` | a part of a URL, percent-encoded | |
| `:json` | a JSON value: numbers bare, text with its quotes | `.json` `.jsonl` `.ndjson` |
| `:xml` or `:html` | text or an attribute | `.xml` `.html` `.htm` `.xhtml` `.svg` |
| `:sql` | a literal with its quotes, `NULL`, `X'00ff'` | `.sql` |
| `:mysql` | the same for MySQL and MariaDB, where a backslash also escapes | |
| `:csv` | a field, quoted when needed | `.csv` `.tsv` |
| `:csvsafe` | the same, with a `'` before what a spreadsheet would take for a formula | |
| `:line` | the value, with control characters as spaces, so it never starts a new line | any other |
| `:raw` | the value as it is: **do not use it in a script** | |

- A blob comes out in hexadecimal, except in `:raw` and in `:sql`, which has its own form.
- For MySQL and MariaDB, name `:mysql`, in a file read as `utf8mb4`: there, a backslash in a `:sql` literal can close it, and the preview warns about those values. With `NO_BACKSLASH_ESCAPES` on the server, `:sql` is the right one.
- In SQL, `%f %d %n %b %e %s` inside a string are refused: `LIKE '%foo%'` would hold the open file's path. Write `%%` for a `%`, as in `LIKE '%%foo%%'`, or a field such as `%{#name}` for the value.
- A filter on a table applies to all the file, with the rules of the screen: `code = 7` also finds a cell with `007`, which comes out as `007`. So the file can have rows the screen, limited to 50,000, does not show.
- A `.sh` starts with `#!/bin/sh` but **is not made executable**: read it before running it. `.bat` and `.cmd` are refused, because `cmd` expands `%VAR%` even inside quotes.
- The preview and the final message warn about values with control or text direction characters, and in a CSV about values that start like a formula. The preview counts only what it looked at.

### Whole records

In a `.json`, `.jsonl`, `.ndjson`, `.csv`, `.tsv`, `.xml`, `.html` or `.htm` file, leave the mask **empty** to write whole records, with the rules of the format: a JSON array of objects, an object per line, a table with a header row, a `<record>` per record, or a page with a table. To write only some fields, start the mask with `@`: `@id, name, #`. Text gives `line_number`, `line` and the groups of the filter. Fields are found in the first 1,000 records: a JSON Lines key that appears only later is left out, and the final message says so.

A `.db`, `.sqlite` or `.sqlite3` file takes whole records too, in a table `records`, and refuses masks and templates. Each value keeps its type: columns have none, so a `007` from a CSV stays `007`. Values from a CSV are therefore text, so compare them as numbers with `CAST(balance AS REAL)`.

### Templates

Files to try all of this are in [demo/](https://github.com/andrelnfernandes/xylem/tree/main/demo) in the repository: the same customers in every format, and ready templates.

For text around the records, save a template as `~/.config/xylem/batch/name.tpl` and type `:name` as the mask; the prompt lists the ones it finds (the first four).

```
%%# a comment
%%header
<h1>%{#name}</h1>
<ul>
%%record
<li><a href="https://x/?id=%{id:url}">%{name}</a></li>
%%footer
</ul>
```

`%%header` and `%%footer` are optional and take only the template's text and the open file's fields. `%%record` is written once per record and may have several lines; with no sections, the whole file is the record. Escapes follow the output file, as in a mask, so a template for a page should be written to a `.html`. A section that does not exist, a repeated one, or a field of a record in the header or footer is an error in the preview. The preview shows the last 3 lines of the header. With no records, nothing is written.

In the record, `%%if condition`, `%%else` and `%%end` choose what to write, and `%%stop if condition` ends the file there, keeping the footer. A condition is written as in the [SQL filter](viewer.md) and sees the record's fields, plus `#` and `#line`:

```
%%record
%%stop if # > 100
%%if balance < 0
%{name} owes %{balance}
%%else
%{name} is fine
%%end
```

`%{#}` is the record's place in what was read, and `%{count}` and the final message count the records that wrote something. The preview says which branches no record looked at took, since it reads only the first 1,000. A line starting with `%%if ` or `%%stop if ` is always one of these.

In the footer, `%{sum:column}`, `%{min:column}`, `%{max:column}` and `%{avg:column}` total the records written, in exact decimal. A number is read as `1234.56`; for other files say how they write it, `%{sum:value:br}` for `1.234,56` or `%{sum:value:us}` for `1,234.56`, and the total comes out the same way. An empty value is no value, and one that is not a number is left out and counted in the final message.

Inside a footer, `%{count}` is how many records were written. A header cannot have it, since it is written before they are read.

In a `.sh`, `%{$HOME}` writes the value of now, while `$HOME` is read when the script runs. A template from someone else is their script: it could write `%{$SECRET:url}` into a command, so look at what the preview says it reads.

## History

At every prompt, **↑** opens the earlier entries as a list, just above the
line, with the last one at the bottom and the cursor on it:

| Key in the list | What it does |
|---|---|
| ↑ ↓ PgUp PgDn Home End | choose |
| Enter | put the entry in the line, to edit or confirm with another Enter |
| typing | show only the entries that have what is typed, in any case |
| Del | take the entry out of the history, for good |
| Esc | close the list, with the line as it was |

What was typed before ↑ filters the list too; a text the prompt brings ready
(the other window's directory in Copy, for example) does not, until you edit
it. While the list is open, the prompt's own keys (F2, F11...) wait for it to
close.

Each kind of prompt (Filespec, Log and destinations, eXecute...) has its own
history, saved in `~/.local/state/xylem/history.toml`, readable only by you,
since it may contain typed commands.
