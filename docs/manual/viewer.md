# The viewer

`V` opens the file in the viewer (Autoview, F7, shows it next to the list).
From the shell, `xy --view FILE` opens the viewer on one file, and `COMMAND | xy --view -` on what a command writes, with no frame around the text; both go back to the shell when the viewer closes (see [The command line](cli.md#one-file-in-the-viewer)).
Binary files open in hex. A big file on disk is not read whole: the viewer reads what the screen shows as it moves (see [Big files](#big-files)). What cannot be read that way shows only its beginning, up to the size limit.
On a link to a folder (a junction, on Windows), `V` goes to that folder.
Spreadsheets, CSV, DBF, SQLite and Parquet open as a table (see [Tables](tables.md)).
A PNG, JPEG, GIF, WebP or BMP image opens as a picture (see [Images](#images)).
Comic books and PDFs open page by page (see [Comics](#comics) and [PDF](#pdf)).

| Key | What it does |
|---|---|
| ↑ ↓ PgUp PgDn Home End | scroll |
| ← → | scroll sideways |
| `H` | hex, from any other view; `H` again goes on to the dump, then, in a file that is not text, to its [runs of text](#the-text-inside-a-binary-file), and once more back to the view the file opened in. The menu line names the other views of the file, each with its key (in a tree: `Hex Dump Text`); a view that no key reaches straight from where you are is in lower case |
| `O` | next encoding (UTF-8, CP850, 1252, CP437, 1251, KOI8-R, UTF-16) |
| `C` | syntax colors on or off |
| `W` | soft wrap on or off |
| `#` or `L` | line numbers on or off (in text mode) |
| `2` `4` `8` | in a text, a tab stop every that many columns; `0` goes back to the one Xylem started with (8, or the `-tN` of [`xy --view`](cli.md)). It stays for the next texts, until Xylem ends |
| `g` or `:` | jump to a line (a byte offset in hex, a row in table mode), or to a part of the file: `40%` goes 40% of the way in |
| `I` | in hex, the [data inspector](#the-data-inspector): the bytes at a cursor as numbers and dates |
| `&` | show only the lines that match, plain text or regex ([filtering lines](filter.md)); in table mode, the SQL filter |
| Ctrl+B | a line of output per record or line shown ([Batch in the viewer](execute.md)) |
| `E` | edit the file; back in Xylem, the viewer shows the new contents at the same place (binary files only with an editor in [`[editors]`](execute.md)) |
| `D` | dump: 64 bytes a row, each one a character of a one-byte codepage (`O` picks CP437, CP850, 1252, 1251 or KOI8-R); `D` again goes back. `H` reaches the dump too, after hex |
| Ctrl+D | with Git on: what changed since the last commit, and back ([Git](git.md)) |
| `T` | table or text, in a file that opened as a table; rendered or source, in a Markdown file. From hex or dump, back to the table, the tree, the document or the picture; in a file with none of these, to its text |
| `U` | in the view of the tagged files (Ctrl+V): untag the file |
| `P` | in an audio file or a video, play it inside Xylem's frame ([Playing audio and video](files.md#playing-audio-and-video)); in the view of the tagged files (Ctrl+V), the previous file |
| Alt+P | in a video, play it with the whole terminal |
| `m` | mark this place; `'` goes to the mark and marks where you were, so `'` again comes back: two places of a text, one key apart. Not in a table or a picture |
| `y` or Ctrl+Insert | copy the file's path to the clipboard |
| Esc or `Q` | close |
| `V` or Enter | close too, as the keys that open the viewer from the list; with `xy --view` they do nothing |

## Searching

**F** searches from the start, **B** backwards from the end,
**/** (or `S`) from the current page and **\\** backwards from it; **Space**
continues in the same direction, **+** and **-** choose the direction. The
match is highlighted. At the search prompt, **F2** toggles case sensitivity
(ignoring case, accents count too: `AÇÃO` finds `ação`) and **F4** goes through
text, regular expression and hex (byte pairs such as `4d 5a`). A `*` in the
middle of the term matches anything on the same line (`error*disk`).

**A regular expression** finds `INV-\d{6}` or `ERROR .* timeout`, with the syntax
of the [line filter](filter.md#regular-expressions); **F1** at the prompt shows
it.

- **`^` and `$`** are the start and the end of a line, and a match stays in one
  line.
- **Case** is ignored unless **F2** says otherwise; accents are not ignored
  here.
- **A match of nothing** is not a match: `x*` finds only where there is an `x`.
- **In hex and dump** it looks through the bytes of the file. For exact bytes
  use the hex mode: `.` does not match a byte that is not valid UTF-8.
- **A bad expression** is refused with the reason, and one that would take more
  than 4 MiB compiled is `too big`.
- **Ctrl+S** (the tagged files) has no regular expression: there the same text
  is read as plain terms.
- **In a file of more than 16 MiB**, read as the screen moves, a match longer
  than 64 KiB may be missed where two of the blocks read meet.

**F3** turns the direction of the search, so F alone does what B does: forward from the start or backward from the end.

## What a program wrote for a terminal

A text with the sequences a program writes for a terminal (`ls --color`, `git log --color`, a saved session) or for a printer (a manual page) is shown as the terminal would show it, and never as it came:

- **Colors** (`ESC [31m`) are shown as colors, and their sequences are taken out of the text.
- **Bold and underline** show as two colors, since a line of the viewer carries a color and nothing else: the `ESC [1m` and `ESC [4m` of a terminal, and the letters struck twice with a backspace of a manual page (`N←N` is a bold `N`, `_←N` an underlined one). Text with a color of its own keeps it.
- **Any other sequence is dropped**, since it could move the cursor or write to the clipboard (OSC 52), and the header counts them, as in `[ANSI: 3 removed]`.
- **`H`** still shows the bytes as they are, and a search looks at the text without the sequences.
- **In a file over 16 MiB**, read through a window, the sequences are shown as `·`, as in any text.

The footer says `Terminal`. A [log](#logs) gets this and the colors of its levels; a patch keeps its own colors.

## Syntax colors

Source code and scripts are colored in about 150 languages (Rust, Python,
shell, C, JavaScript, SQL, YAML, Markdown...), recognized by extension, by name
(`Makefile`) or by the first line (`#!/bin/bash`). The default is
`syntax_highlight` (page 2 of the [configuration](configuration.md)). Colors
stay readable on the current theme's background, and only the first 20,000
lines are colored, and no line longer than 10,000 characters, so huge files
never slow the viewer down.

## Rendered Markdown

`.md` and `.markdown` files open rendered, also in Autoview, inside archives and compressed (`x.md.gz`), and the frame says `RENDERED`. `T` shows the source at the same place, and comes back; `H` goes through rendered, hex and dump.

You see headings, bold, italic, strikethrough, code, code blocks with syntax colors (`C` turns them off), nested and numbered lists, task lists (`[x]`), quotes, rules and tables. Nothing is ever fetched, and a link opens nothing but another Markdown file beside it (below):

- A link shows its real address beside its text, as in `safe <https://example.com>`, so the text cannot pass for another address.
- An image is a line of text: `[image] caption <photo.png>`.
- A Mermaid diagram is a code block labelled `mermaid`.
- Raw HTML and HTML comments stay visible as text.
- The YAML block at the start of a file is a code block labelled `yaml`.

The text always fits the window, so `W` does nothing here; ← → reach the columns of a table too wide for it. A search looks at the text on the screen, addresses included, and finds a phrase that wraps onto the next row. `g` and `#` count the lines of the source. Ctrl+B works on the source's lines, all of them. `&` goes to text mode and filters there.

A file over 8 MiB opens as its source, with a note. Rendering also stops at the time limit (3 s, 100 ms in Autoview) or at its memory limit, and the header then says `(rendered only the start)`. A table shows at most 256 columns. Control characters show as `·`, including those written as entities like `&#27;`.

**Following a link.** With V, a link to a heading of the same file (`#install`), to another Markdown file by a relative path (`setup.md`, `docs/setup.md`) or to both (`setup.md#install`) can be followed. **Tab** and **Shift+Tab** choose the next or the previous one, and **Enter** follows the one chosen; with no link chosen on the screen, Enter closes the viewer, as before. The other file opens in the same viewer, rendered, at the heading the link names, or at its start. A heading is named as GitHub names it: lowercase, spaces as `-`, other punctuation left out, so `## Setup (Linux)` is `#setup-linux`, and a second heading with the same name is `#setup-linux-1`. **Backspace** goes back to where you were, through up to 1,000 links. With the mouse on, a click on a link follows it, and a click on `Backspace` in the footer goes back; the side buttons of a mouse (back, forward) do not reach Xylem. The footer shows `Tab link` when there are links, `Enter follow` when one is chosen on the screen, and `Backspace back` when there is somewhere to go back to.

A Markdown file is treated as hostile, and a link never opens, runs or fetches anything else. These are never followed, and show as before, their address beside the text:

- a link with a scheme: `https:`, `http:`, `file:`, `mailto:`, any other;
- an absolute path (`/etc/x.md`, `//host/x.md`, `C:/x.md`), a path with a `\`, a `?` or a control character;
- a file whose name does not end in `.md` or `.markdown`, including one whose real name does not (a link `x.md` that is a symbolic link to `x.txt`);
- a path that leaves the folder of the first file opened: by `..` above it, or through a symbolic link, the real path is what counts;
- a folder, a device or anything else that is not a regular file, and a file over 8 MiB (the limit of rendering) or one that does not render;
- inside an archive or on a remote machine, a link to another file: only links to a heading of the same file are followed there.

A link that cannot be followed shows why in the note, and the view stays. Autoview (F7) follows no link.

Markdown itself hides a few things: link definitions that nothing uses, and table cells beyond the columns of the header. To see everything, `T` shows the source. Italic and strikethrough depend on the terminal and its font, so they also have a color of their own.

## JSON, YAML and TOML

A `.json` (also `.geojson`, `.har`, `.webmanifest`, and `.jsonc` and `.json5` with comments and trailing commas), a `.yaml` or `.yml`, and a `.toml` (also `Cargo.lock`) open as a tree that folds, and the frame says `TREE: JSON`. A minified file of one line reads as easily as any other. A tree of up to 2,000 nodes opens all open; a bigger one shows its first level.

| Key | Action |
|---|---|
| ↑ ↓ PgUp PgDn Home End | move the cursor |
| → | open the node (again: go into it) |
| ← | close the node, or go to the one above it |
| `Enter` | open or close the node |
| `*` | open everything under the node |
| `k` | copy the path of the node: `.servers[2].name` in JSON, `servers.2.name` in YAML and TOML. A key with a line end, a control or a text direction character is put between quotes with those escaped (`\n`, `\u202e`), so pasting the path in a shell never runs a line of it |
| `c` | copy the value of the node. A text, a number or another single value is copied as it is, a text without its quotes. An object or a list is copied as JSON, whatever the format of the file: in YAML and TOML, a value JSON has no word for (a date, `1_000`, an alias) becomes a text, and anchors and tags are left out. A text with a line end, a control or a text direction character is copied between quotes with those escaped. A long text is copied whole: the tree keeps its first 4,096 characters, and the file is read again for the rest. Inside an object or a list copied as JSON, a text stays cut at 4,096 characters, and the note says so. A value or a node of more than 1 MiB is not copied |

The footer shows the path of the node under the cursor. A search (`F`, `B`, `/`) looks at keys and values, also inside closed nodes, and opens the way to what it finds. It also finds a key with its value as the row shows them: `voted: false`, `label: "1"`. `T` shows the text at the node's line, and comes back; `H` goes through tree, hex and dump. `&`, `g`, `#` and Ctrl+B work on the lines of the text.

- A closed node shows what it holds: `{12 keys}`, `[340 items]`.
- A number is shown as the file writes it: `12345678901234567890` stays so, and `1_000` in TOML too.
- A string shows a line end as `↵`.
- A key that appears twice in one object is shown twice, marked `dup key`, and the header counts them. Programs disagree on which of the two wins, which can hide a value from a review.
- A YAML anchor shows as `&a1` and an alias as `*a1`: an alias is never expanded, so a file built to multiply itself (a "billion laughs") costs no more than its text. A tag (`!Ref`) shows before its value. Several documents are shown under one root, as `document 1`, `document 2`...

A file that is not valid, or nested deeper than 512 levels, opens as text, and the note says why and on which line. The tree is built from the whole file: one over the read limit opens as text. The tree also stops at 2,000,000 nodes (about 170 MiB of memory) or when building it takes too long; it then holds only the start of the file, and the header says `(tree of the start only)`. `T` still shows all the text.

## Jupyter notebooks

A `.ipynb` opens rendered, cell by cell, and the frame says `RENDERED`. At the top: the kernel, and how many cells of each kind there are.

- A Markdown cell is rendered as a Markdown file is.
- A code cell shows `In [n]:` and its code, in the colors of the notebook's language.
- Its outputs follow, marked `Out [n]:`: the text of a stream (`stderr:` when it is the errors), the text of a result (or its Markdown, rendered), and an error with its traceback, without the traceback's ANSI codes.
- An image, HTML, JavaScript, SVG or LaTeX output is one line that says what it is and how big, as `[image/png, 34 KiB: not shown]`. Nothing in a notebook is run: not its code, not the scripts of its outputs, not its widgets.
- A raw cell is shown as it is.

`T` shows the notebook's JSON, and `H` its bytes. A file that is not a notebook this viewer can read (broken JSON, an unknown format) opens as its source, with a note. Notebook format 3 (with worksheets) is read too.

## Office documents

Word (`.docx`, `.docm`, `.dotx`), OpenDocument text (`.odt`), PowerPoint (`.pptx`, `.pptm`) and Impress (`.odp`) files open as a document: headings, paragraphs, lists, tables, bold, italic and links, with each link's real address. A presentation shows each slide under `Slide n`, with its speaker notes after it. Footnotes and comments, with their authors, come at the end. An image is a line, as `[image: media/image1.png]`. The text of a document is never read as Markdown.

Before the text, a block says what the document has besides it, since much of it does not show in the program that made it:

- who wrote it, who saved it last, when, and with what;
- `Contains macros`, when it has them. They are never read or run;
- `Fetches from outside when it opens`: a remote template, an OLE object or a frame that point outside the file, with their addresses. A remote template is how attacks like Follina (CVE-2022-30190) came in. Nothing is ever fetched here;
- the embedded objects, by name and size, and the count of other external links;
- tracked changes: inserted text shows as `[inserted: ...]` and deleted text as `[deleted: ...]`, since what was deleted is often what matters;
- hidden text (`[hidden: ...]`), white text and text of one point (`[invisible: ...]`), and hidden slides.

`H` shows the bytes, and comes back; `T` says the document has no text of its own. Every part of the file is decompressed only up to a limit (64 MiB each, 256 MiB in all; 4 MiB in Autoview), and the header says when the document was cut. An XML part with a DTD, or nested deeper than 256 levels, is refused. The old `.doc` and `.ppt` open in hex, as before.

## Ebooks

EPUB (`.epub`, versions 2 and 3), FictionBook (`.fb2`, and `.fb2.zip` with one book alone inside) and Mobipocket (`.mobi`, `.azw`, `.prc`; see [Mobipocket](#mobipocket)) open as a book to read. In a terminal that draws pictures the images of a book show on the page: a small one (a formula) inside its line, a larger one as a figure between the paragraphs. Elsewhere an image is a line of the text, as `[image: cover.jpg]`. `A` opens the image on the page by itself (see [the images of a book](#the-images-of-a-book)).

**The book.** It opens at a title page: the title, the author, who published it and when, how many chapters and words it has, and what the report warns about, if anything. The text is a column in the middle of the window (70 cells by default), with paragraphs indented as in a printed book and each chapter's title centered under an ornament. A break between scenes (`* * *`) is drawn as one. The footer says the chapter you are in, how far you are in the book, and the time left in the chapter and in the book.

| Key | What it does |
|---|---|
| Space, PgDn | the next page (PgUp the one before) |
| `]` `[` | the next or the previous chapter |
| Tab | the contents: ↑↓ choose, letters narrow the list, Enter goes, Esc closes; Backspace then goes back to where you were |
| Enter | the notes called on the page, in a box: ↑↓ scroll it, any other key closes it |
| `A` | the image on the page, as a picture; Esc comes back to the book |
| `g` | go to a line, or to a part of the book: `40%` |
| `R` | remember where the book stopped; `R` again forgets the book |
| `I` | the report on the file, and back to the book |
| `Z` | the text alone, without the frame and the footer; Esc comes back |
| `/` `\` | search forward or back; `+` and `-` go to the next or the previous match (Space turns the page here) |
| `J` | paragraphs that a conversion cut in two, joined (on when the book opens); again, as the book has them |
| `T` | the book in pages, in a terminal that draws pictures (see [A book in pages](#a-book-in-pages)) |
| `H` | the bytes, and back |
| Esc | close |

The notes of a book (an EPUB `aside` of type footnote, the `notes` body of an FB2) are not in the text: each call is a superscript (`¹`), and Enter shows the notes called on the page. A Mobipocket book keeps no notes apart: a call there leads to a paragraph of the text, and Enter shows that paragraph. In the report they are where the book has them.

### A book in pages

In a terminal that draws pictures, `V` on an EPUB or a Mobipocket book opens it in pages, set as a printed book is: in its own fonts and with its own style sheets (a Mobipocket book has neither: it is set in Xylem's, with the alignment, the indents and the sizes its text asks for), the lines justified as the book asks, its figures, tables and lists in place. `T` goes to the text described above and back, at the same place. A FictionBook, a book inside a compressed file or an archive, and Autoview stay text.

| Key | What it does |
|---|---|
| Space, PgDn, → | the next page (PgUp, ← the one before) |
| Home, End | the first and the last page |
| Tab, `]` `[` | the contents, and the next and the previous chapter, as in a PDF |
| `/` `\`, `}` `{` | search forward and back from the page on the screen, and the next and the previous match |
| a click on a note's call | the note, in a box over the page |
| Enter | the notes called on the pages on the screen |
| a click on a link | the page it leads to; Backspace comes back |
| `+` `-` `0` | larger type, smaller, and back to the size of the terminal's text |
| `Y` | the book's fonts, Noto Serif, and the fonts of `book_fonts`, in turn |
| `J` | paragraphs a conversion cut in two, joined; again, as the book has them |
| `N` | night: the colors turned over |
| `T` | the text; again, the pages |
| `R`, `I` | remember where the book stopped, and the report, as in the text |
| Esc | close |

**The page.** The type is the height of a cell of the terminal, times the steps of `+` and `-` (15% each, from 50% to 300%). The margins are twice the type, at most an eighth of the page. When the viewer is wider than it is high, two pages show side by side (**Two pages side by side in comics**, `reader_spread`); one page alone is never wider than four fifths of its height. The pages are laid out again for another size of the viewer, another type, `Y` or `J`, and the page on the screen is then the one with the same place in the book. `R` keeps the place as the text keeps it, so a book remembered in pages opens in the text at the same place, and the other way round.

**What is set.** The book's CSS (CSS 2.1 selectors and the properties of type, alignment, indents, margins, padding, page breaks, list markers, `float` for images), after Xylem's own sheet for HTML:

- **Fonts:** those of `@font-face`, TTF, OTF, WOFF and WOFF2, obfuscated ones included. A family the book does not bring is Noto Serif, built into Xylem: no font of the system is read for a book, so it looks the same on every machine and over SSH.
- **Images:** a figure is centered between the paragraphs, a small image goes in its line, and one with `float` goes to its side with the lines around it. The size comes from the image's pixels, or from `width` and `height` of the CSS or of the element; never wider than the column nor taller than the page.
- **Lists:** the marker hangs left of the item's first line: `disc`, `circle`, `square`, numbers, letters, Roman and Greek numerals, or none, from `list-style-type` or the `type` attribute; `start` and `value` are read.
- **Tables:** each column as wide as its content asks, shared out as a browser does when the table is wider than the page; `colspan`, `rowspan` and `align` are read. A row of the table is never cut between two pages. A row of one cell (the tables a conversion uses to lay out a page) is set as paragraphs. Borders and backgrounds are not drawn.
- **Hyphens:** a line the book allows to break inside a word (a soft hyphen, `&shy;`) ends with a hyphen, and room is kept for it. Xylem hyphenates no word of its own.
- **Joined paragraphs:** a book converted from a PDF often cuts a paragraph where a page of the PDF ended. Two paragraphs of the same element and class, together at least 150 characters long, the first not ending in `.` `!` `?` `:` or `…` and the second starting with a small letter, are joined, in pages and in the text. `J` turns it off; the footer says how many were joined.

**`Y`, the font.** The option `book_fonts`, only in the [configuration file](configuration.md#the-configuration-file), lists fonts to read the book in: names of families, found with `fc-match` (Linux and the BSDs), or paths of `.ttf`, `.otf` and `.ttc` files, at most 16 (`book_fonts = ["Literata", "~/fonts/Inter.ttf"]`). `Y` goes through the book's own fonts, Noto Serif and each font that could be read, and the footer names it. A name that `fc-match` does not find, or a file that is not a font, is left out, and the footer says `not found`. Over SSH they are the server's fonts.

**Other scripts.** Noto Serif has the Latin, Greek and Cyrillic letters. When a book has letters that neither its own fonts nor Noto Serif have (Devanagari, Arabic, Hebrew, Thai, Chinese, Japanese, Korean and so on, in a book that brings no font for them, as a Mobipocket book never does), Xylem asks `fc-match` for a font of the system that has the most used of them, sends it to the book's process and asks again, up to 24 fonts of 32 MiB each and 96 MiB in all. Such a font is used only for the letters the others lack, so the rest of the book is set as before, and a book with a font for every letter reads no font of the system. The note of `Y` says how many were taken. Where there is no `fc-match` (Windows, macOS) or no font for a script, those letters show as empty boxes and the footer says `Some letters of this book have no font on this system`; `T` shows the text, which the terminal draws in its own fonts.

**Search, notes and links** are those of a PDF: the match is marked on the page, and the search does not go round the book. The notes are not set in the pages: a click on a call shows its note, and Enter the notes called on the screen. A link to another part of the book goes there; an address on the internet is only shown (`Xylem opens no address`).

**Shut in.** The book is read, laid out and drawn by a process of its own, shut in on Linux as the PDF's is (see [Shut in, on Linux](#what-is-read-and-the-limits)): it reads the book and the fonts it is sent, and writes the pages back; any other call stops it. The fonts of `book_fonts`, and those of the system taken for other scripts, are read by the viewer as bytes, without looking inside, and interpreted only in that process. A book's fonts are read within ceilings: 64 fonts, 16 MiB each unpacked and 64 MiB in all; a WOFF2's stream is read only up to the size it declares. If the process stops, the viewer starts it again at the same page, up to three times, and then goes back to the text with the reason in the footer.

**Not yet:** a FictionBook in pages, hyphenation by dictionary, the borders and backgrounds of tables, a text set to a side with `float`, and a link on an image.

### The images of a book

**On the page.** In a terminal that draws pictures (where `V` draws [images](#images) with the terminal's graphics), the book shows its images where it has them, in an EPUB, a FictionBook and a Mobipocket book alike:

- **a small image** (up to 48 pixels tall, as the formulas of a technical book are) goes inside its line, as tall as the line, between the words around it. One that is dark ink on a light background, with no color, is drawn in the color of the text, so a formula reads as the words do in any theme;
- **a larger image** is a figure, a block of its own between the paragraphs, in proportion to the text and never wider than the column or taller than the screen. As the page scrolls, the rows of it on the screen are shown. A figure in a heading, in a link or in bold comes out to a block of its own after it; one in a cell of a table (in an EPUB) comes out before the table. In the text of a list item, or in a cell of a FictionBook table, it stays a line.

The size of each image comes from its own first bytes (at most 64 KiB of them), never from what the book says: an image whose size cannot be read stays a line. The terminal keeps at most 64 of these images (32 MiB) at a time, and the decoded ones in memory take at most 64 MiB; those not seen for the longest go first. In Autoview, in tmux, in other terminals, and with **Pictures inside the lines** off (**H** on page 5 of F12, `reader_pictures = false` in the file), the book is text and every image a line, as before; `A` opens each one either way.

**By itself.** `A` opens the first image whose line is on the page. It takes the place of the text and is shown as any [image](#images) is: whole, drawn by the terminal in a terminal that draws pictures and in half blocks elsewhere. The header names the part of the book it is (`book.epub: OEBPS/images/fig1.png`; in a FictionBook, the id of the file embedded in it, as `book.fb2: cover.jpg`; in a Mobipocket book, the number of its record, as `book.mobi: 214`), and the footer says its format and size and which image of the book it is: `PNG 800 x 600, RGBA  ·  3 of 12`.

| Key | What it does |
|---|---|
| `]` `[`, Space | the next or the previous image of the book, in the order of the text; one that cannot be shown is passed over |
| `+` `-` `0` `1`, arrows, PgUp, PgDn | enlarge, reduce and move over the picture, as in any image |
| Esc | back to the book, where it was |

In the report (`I`), Tab stops at the line of each image too, and Enter opens it.

- **Nothing is fetched.** An image whose address is on the internet is never asked for: the note says `This picture is on the internet: not fetched`, and the report counts them (`Images: 12 (2 from outside, not fetched)`). An address is only ever taken as the name of a part of the book itself.
- **What tells an image** is its first bytes, never its name or what the book says of it. A part that is not a PNG, JPEG, GIF, WebP or BMP image is not shown (`Not a picture Xylem reads`): an SVG drawing, or an image a book with DRM keeps encrypted.
- **Limits:** a part is read whole or not at all, within the limit of a part of a book (64 MiB), and decoded within the limits of `V` for images (64 million pixels). One image is in memory at a time. A FictionBook keeps its images as text inside its one file (base64): the file is read again for each image, and one past the part of the book that is read is not shown. A Mobipocket book keeps each image as a record of its file, which is read again for each one too.
- **While it is read** the book stays on the screen; Esc then stays in the book.
- An image written inside the page itself (`data:`) stays a line. A book with more than 10,000 images opens only the first 10,000.
- The bytes (`H`, `D`) are the book's, so they are not offered over an image: Esc first.

**Remembering where you stopped.** `R` remembers the book: when you close it, Xylem keeps the chapter and the line you were at, and the next time the book opens there, saying `Back at chapter 7 (R forgets this book)`. The footer of a remembered book starts with `[R]`. The book is known by what it says it is (its identifier) and its size, not by its name, so a book moved or renamed is still known, and another file with the same name is another book. `R` again forgets the book and deletes what was kept of it. A book you never pressed `R` on leaves nothing behind.

**The time spent reading** is kept for the books remembered with `R`, if you turn it on (**E** on page 5 of the [configuration](configuration.md#reading-time)). The title page and the report then say how long you have read the book, in how many sessions, how far you got and since when; the report lists the sessions. The footer shows the time of this session.

**The report** (`I`) is what the file is before the text: what the book says of itself (title, authors, publisher, language, date, identifier, subjects, series, the program that made it), and what it carries besides its text, since a book from anywhere is a file from anywhere:

- scripts: `<script>` elements, `onload` and the other event attributes, `javascript:` links, and the parts an EPUB says are scripted. They are never run; a reader that runs scripts would;
- what a reader would fetch from outside when the book opens: images, style sheets, fonts and frames with an address on the internet, listed. Fetching them tells whoever is there that the book was opened, and from where. Nothing is fetched here;
- forms, frames and embedded objects, counted, and the number of links to outside;
- DRM: an EPUB whose chapters are encrypted says by what (Adobe ADEPT, Readium LCP, Apple FairPlay) and cannot be read. A Mobipocket book with DRM says so, and shows what it says of itself and none of its text. Obfuscated fonts, common in books sold without DRM, are only counted;
- in an EPUB, the parts the package lists but the file does not have, those it has but does not list, and addresses that climb out of the package;
- in an FB2, the files embedded in it (their number, types and size), decoded only when `A` opens one as an image, and an encoding it declares that Xylem does not know;
- in a Mobipocket book, the images it carries (their number, types and size), how its text is compressed, and a code page Xylem does not know (the text is then read as UTF-8).

Then come the contents, as links (Tab and Enter follow them), and the whole text, with the notes where the book has them.

**Settings** (page 5 of the [configuration](configuration.md)): the width of the column (or the whole window), paragraphs indented and touching or apart with a blank row, justified text, the reading speed the time left is counted with, and the pictures on the page. With Nerd Fonts on (**M** on page 2), the ornaments are leaves, the progress bar is drawn with the font's own glyphs, and the footer and the contents get icons.

**What is read.** An FB2 is read in the encoding it declares (UTF-8, UTF-16, Windows-1251, KOI8-R and the others of `O`), and `T` shows its XML. An EPUB is a ZIP: every part is decompressed only up to a limit (64 MiB each, 256 MiB in all; 4 MiB in Autoview, which says `V shows it as a book` when a book is bigger), and an FB2 is read up to 64 MiB, and the report says when only the start of the book was read. No DTD is ever read or fetched, an XML with entities of its own is refused, the text never goes in as Markdown, and the addresses in a book are taken only as names of its own parts, never as paths on the disk. Comic books and PDFs have sections of their own: [Comics](#comics) and [PDF](#pdf).

### Mobipocket

A Mobipocket book (`.mobi`, `.azw`, `.prc`: the old format of the Kindle) opens as the other books do, with the title page, the report, the contents, `R` and the time read. What tells one is its name and its first bytes (a Palm database of type `BOOKMOBI`); a `.prc` that is a Palm program stays bytes.

- **The chapters** are what the book puts between its page breaks; a page break with nothing after it makes no chapter. A chapter is named by the heading it starts with; else by the line of the contents that leads to its start; else by its first line, when that line is short and set apart (bold, centered or large), as books made from a word processor have their titles; else `Chapter 7`.
- **The contents** are the book's own table of contents, when it says where that is: each line of it that is a link becomes an entry, and a list inside a list is a level deeper. A page with fewer than three links is not taken as one. A book with no such page gets the list of its chapters.
- **The links** of this format name a byte of the text, not a place with a name. Each leads to the line that byte is in: the heading, when it points at one, else the paragraph that starts there.
- **The text** is read as Windows-1252 or UTF-8, as the book says, plain or with PalmDOC compression, up to 64 MiB (4 MiB in Autoview). It is HTML of an old kind, read as a browser would: nothing has to close, and nothing in it is run or fetched.
- **`T`** goes from the pages to the text and back where the book is in pages (see [a book in pages](#a-book-in-pages)); elsewhere it has nothing to show, since the file is not text; `H` shows its bytes. `J` (joining cut paragraphs) is not offered.

**Not read**, and said on the title page and in the report, with what the book says of itself (title, author, publisher):

- a book with DRM, which is most of those bought;
- a text compressed with HUFF/CDIC, which some books made for sale use;
- a book that is only Kindle Format 8 (`.azw3`). A file that carries both an old copy and a Kindle Format 8 one is read from the old copy, and the report says so.

**The file is hostile**, like any other. The format is known only from what people found by taking books apart, so every position and size the file gives is checked against the file before it is used: a record that would start outside the file, or before the list of records, is not read; what is decompressed never passes the limit of the text, whatever the book claims; a copy in the compressed text never reaches before its own record; and the time limit of the viewer stops a book that takes too long. An image is a record after the text and no other, shown only if its first bytes are those of an image.

## Norton Guides

A Norton Guide or an Expert Help guide (`.ng`), the hypertext help of DOS and Clipper, opens one screen at a time, as its reader did. A file needs both the `.ng` name and the guide's signature; anything else opens as before.

- **The first screen:** the guide's title and credits, what made it, and its menus, each item a link.
- **An entry:** one on the screen at a time, under the way that leads to it (`Language › Classes › TBrowse`). A list entry shows its lines, each a link; a text entry shows its text with the guide's layout, then its see-also links. A link that points nowhere says `(broken link)`.

**Going through it.** The first link of a screen is chosen. **Tab** and **Shift+Tab** choose the next or the previous one; **Enter** goes to the entry it leads to. **]** and **[** go to the entry after and the one before (those the entry names, else its neighbors in the file). **Backspace** goes back to where you were, through up to 1,000 screens; with nothing to go back to, it goes up, to the list the entry is under and then to the first screen. With the mouse on, a click on a link follows it, and a click on `Backspace` in the footer goes back. In a guide Enter never closes the viewer: Esc does. The footer says where you are: `Entry 25 of 59`.

**Searching.** A search (`/`) looks through the whole guide: with nothing more on the screen, it goes on through the other screens, in order, and shows the first that has it. From the start or the end, it begins at the first or the last screen. Backspace comes back to where the search began.

**How it looks.** Bold, underline and reverse are those of the terminal. A guide's DOS colors are not sent to the terminal: each becomes the color of the theme that stands for its hue (green, cyan, red, magenta, yellow), bold when it is a bright one; text on a colored background is reverse in that color. The lines of a menu and of a list look as the guide wrote them, and the chosen one is highlighted. The guide's characters are code page 437, with the glyphs DOS drew for the bytes 1 to 31 (`☺ ♥ ► ▲`); nothing in a guide reaches the terminal as a control character.

A guide is a web of offsets that could lie: each one is checked against the file, each count against its own record, and the spaces a line expands to have a limit. What is wrong with a guide is listed on its first screen, under "Problems in this guide", and the rest still shows. A guide is read whole, up to 64 MiB; `H` shows the bytes.

The format is known thanks to Dave Pearson, who worked it out in the 1990s and has kept Norton Guides readable ever since: <https://www.davep.org/norton-guides/>. Xylem's reader is its own code, written from his description of the format; it includes no code from his readers.

## Images

`V` on a PNG, JPEG, GIF, WebP or BMP image shows the picture, whole and with its proportions, in the middle of the screen. The header says the format, the size in pixels and the kind of color: `PNG 800 x 600, RGBA`.

In a terminal that draws pictures the picture is drawn by the terminal itself, with the pixels of the screen: a diagram or a screenshot is as sharp as in an image viewer, and the text in it can be read. An image larger than the viewer is made smaller to fit; a smaller one is shown at its own size, never enlarged. It works over ssh too, since the terminal that draws is the one in front of you.

**Which terminals draw pictures.** Xylem uses one of three ways, the first the terminal has:

| Way | Terminals | What it gives |
|---|---|---|
| Kitty's protocol | Kitty, Ghostty, [Noctty](windows.md#pictures-noctty) (Windows) | every color; the terminal keeps the picture |
| iTerm2's protocol | iTerm2, WezTerm, mintty | every color; the picture is sent again when it changes |
| Sixel | Windows Terminal 1.22 and later, foot, xterm started with `-ti vt340`, mlterm | 256 colors a picture; sent again when it changes |

Kitty's protocol is used only in the terminals of its row, known by their `TERM`. The other two are used in any terminal that says it has one when Xylem asks, whatever its name, so a terminal not in the table may draw pictures too. Konsole, Warp and Contour say they have one and stay in half blocks: they leave marks on the screen when a picture changes. In Windows Terminal a picture is less sharp than in Kitty when the font is large: the terminal measures a Sixel on cells of 10 by 20 pixels and stretches it to its own. `xy --graphics` prints what the terminal answers and the way taken.

In any other terminal, in tmux and in the terminal inside Xylem, the picture is drawn with half-block characters, two pixels to a cell. A screen of 200 by 60 cells then shows 200 by 120 pixels: enough to tell what the image is, not to see its detail. A picture smaller than the screen grows by a whole number of times, each pixel a square.

**Pictures in the viewer** (**S** on page 2 of F12, `pictures` in the file) chooses: `auto` uses the terminal's graphics where it has them, `blocks` always draws half blocks and never asks the terminal what it has. The information page (`?`) says, under Pictures, which one is in use and why. Xylem asks the terminal once, when it starts, and waits at most a second for the answer (a fast terminal answers at once).

**Naming the way.** In the file, `pictures` also takes `"kitty"`, `"iterm2"` and `"sixel"`: that way is used whatever the terminal says. It is for a terminal that has one and does not say so: the terminal of VS Code draws Sixel once `terminal.integrated.enableImages` is on, and does not list it.

**Finer blocks.** `blocks` in the file chooses the characters of a picture drawn without the terminal's graphics: `"half"` (the default), `"sextants"` (two by three little blocks a cell) or `"octants"` (two by four). The finer ones show shapes better and colors worse, since a cell still has only two colors: good for drawings and diagrams, not for photographs. They need a terminal that draws those characters itself (octants: Kitty, Ghostty, foot, GNOME Terminal; sextants: also Alacritty, WezTerm, Windows Terminal 1.25); elsewhere they come from the font, which may not have them.

**Compressed where it is safe.** Xylem also asks the terminal its name and version, and goes by that answer, not by `TERM`. To Kitty, and to Ghostty from 1.4.0 on, the pixels go compressed (zlib), which weighs much less over ssh: a picture of 1500 by 900 pixels is about 7 MiB uncompressed. Ghostty before 1.4.0 could crash on a compressed picture (fixed in 1.4.0), so it gets them uncompressed, and so does a development build of 1.4.0 or a terminal that does not say its version. The information page says `compressed` when they go so.

- **What tells an image:** its first bytes, never its name. An image with the wrong extension opens as a picture, and a `.png` that is not one opens as whatever it is.
- **`+` and `-`** make the picture larger and smaller, half as large again at each press; `-` stops at the size that shows it whole. **`1`** shows it at its actual size, a pixel of the image for each one of the screen (in half blocks, for each half of a cell), which is how the text of a large diagram is read. **`0`** fits it whole again. The footer says the size in percent.
- **The arrows** move over a picture that does not fit, a quarter of what shows at a time, and PgUp and PgDn almost a whole screen. They stop at the edges.
- **A large image enlarged:** the viewer keeps a smaller copy of an image larger than the screen. The first time it is enlarged the copy shows at once and the whole image is read meanwhile, then takes its place, sharp. It stays in memory while the viewer is open.
- **`H`** shows the bytes, `H` again the dump, then the runs of text inside the file, and once more the picture. `D` goes to the dump and back. A picture has no text, so `T` only goes back to it from the bytes.
- **While it is read:** the image is decoded in the background and its bytes show meanwhile (in Autoview, an empty frame). Every key works then, and Esc closes the viewer at once.
- **Animated GIF and WebP:** only the first frame, and the header says so (`frame 1 of 12`).
- **A photo taken with the camera turned** is shown the right way up, by what the camera wrote in it.
- **Transparent parts** show the screen behind the picture.
- **Inside an archive or on a remote machine** it works the same.

The image is read by Xylem itself, with no outside program. What goes to the terminal is the pixels Xylem decoded, never the file or its path. It is decoded in a process of its own (`xy --image-worker`), one for each image, with a ceiling on its memory; on Linux that process is shut in as the PDF's is (see [Shut in, on Linux](#what-is-read-and-the-limits)) and opens no file, since the bytes of the image are sent to it. What comes back is checked against the limits asked for. If the process ends badly (out of memory, stopped), the bytes stay and the note says why, and Esc or the cursor on another file stops it. Its size is read first: an image of more than 64 million pixels, or a file over 256 MiB, is not decoded, and the note says why. An image that cannot be read stays as its bytes. A PNG that was converted as if it were text (each CR LF in it made LF, as a Git checkout or commit with the wrong attributes does, or the other way round) is told by its signature, which exists for that: the note says so, and the list's file type too. Such a file is damaged all through and no program reads it; the copy from before the conversion is the way back.

- **Autoview** (F7) shows the picture of each image the cursor passes over, and its frame says the format and the size. It decodes less than `V`: an image of more than 8 million pixels, or a file over 16 MiB, shows its bytes there, and the note says why; `V` shows it.
- **Among the tagged files** (Ctrl+V), Space goes to the next file, as `N` does, and `P` to the one before: a picture has nothing to search, and `+` and `-` are its zoom.

SVG, HEIC, AVIF, TIFF and camera raw files are not read.

## Comics

`V` on a comic book (`.cbz`, `.cbr`, `.cb7` or `.cbt`) reads it as a comic is read: a page at a time or two side by side, panel by panel, as wide as the screen, and it remembers where you stopped. In a terminal that draws pictures the pages show with every pixel; in any other terminal, in half blocks. What the file is inside comes from its first bytes, not from its name: a `.cbr` that is a ZIP is read as a ZIP, and a `.cbz` that is a RAR as a RAR.

| Key | What it does |
|---|---|
| Space, PgDn | the next page; on a page enlarged, down it first, and the next page at its bottom; read panel by panel, the next panel |
| PgUp, Backspace | the page before; on a page enlarged, up it first; read panel by panel, the panel before |
| ← → | the page before and the next, while the page shows whole |
| Home, End | the first and the last page |
| `g` | a page by its number |
| `]` `[` | the next and the previous panel, on to the next page and back |
| `2` `4` `6` `8` | the page cut into that many parts, for `]` and `[` |
| `W` | the page as wide as the screen |
| `+` `-` `1` | larger, smaller, a pixel of the page to a pixel of the screen |
| `0` | the page whole again |
| a drag with the mouse | that part of the page alone, as large as fits; a click, the page whole |
| `R` | remember where the reading stops; again, forget it |
| `I` | the report on the comic; again, the pages |
| `M` | read from right to left (a manga); again, from left to right |
| Esc | close |

The footer says where you are: `page 3 of 24`, `pages 4–5 of 24`, `panel 2 of 7`, `part 3 of 6`; the header, the name of the page in the comic.

### The pages

- **The pages** are the images in the comic (JPEG, PNG, GIF, WebP, BMP), in natural order: `page2` before `page10`, folder by folder, without regard to case. Hidden files, `__MACOSX` and `Thumbs.db` are left out. Images in AVIF, JPEG XL, TIFF or HEIC are not read, and a note says how many were left out.
- **The next three pages are read ahead** while you read the one on the screen, and the two before it stay, so a page usually turns at once. With the terminal's graphics, a page is kept at its full size and made the size of the screen in the background, so turning it and zooming into it need no second reading; a page of more than 24 million pixels is kept smaller. The pages kept take at most 384 MiB. Esc closes the viewer at once, whatever is being read.
- **A page that cannot be shown** (not an image, damaged, over 64 MiB) says so in the note, and the other pages are still read.
- **Among the tagged files** (Ctrl+V), Space past the last page goes on to the next file.

### As wide as the screen, and the zoom

A whole page at the height of a terminal has letters too small to read. **`W`** shows the page as wide as the screen, which is how a comic is read: Space goes down the page and turns it at its bottom, and PgUp goes up and opens the page before at its bottom. The footer says `width` and the size in percent. `W` again, or `0`, shows the page whole.

**`+`** and **`-`** enlarge and reduce, from the width too, and the arrows move over the page. The zoom and the width stay from page to page; each new page opens at its top.

### Panel by panel

**`]`** shows the next panel alone, as large as it fits the screen, and **`[`** the one before; after the last panel of a page comes the first of the next one, and `[` goes back the same way. The panels are found by the gutters between them, the plain strips of paper that run across the page, and read from left to right, from the top down. The footer says `panel 2 of 7`. Once you read panel by panel, **Space** and **PgDn** go on to the next panel too, and **PgUp** and **Backspace** back, so the whole comic reads with Space alone; `0`, `W` or a drag with the mouse go back to reading by pages. A click shows the page whole for a look, and `]`, `[` or Space then go on from the panel you were on.

A page whose art runs to its edges, or has no gutters across it, has no panels found: it shows whole with a note, and the next `]` goes on. For such pages there are two ways:

- **A drag with the mouse** over the page marks a part, and that part shows alone, with nothing of the page around it, as large as it fits, at once. The arrows and Space move only within it. A click, or `0`, shows the whole page again, and so does turning the page. It works for any picture in the viewer, not only comics.
- **`2`, `4`, `6` and `8`** cut the page into a grid of that many equal parts: `2` into a top and a bottom half, `4` into 2 by 2, `6` into 3 rows of 2, `8` into 4 rows of 2. The first part shows at once, and `]` and `[` go through them row by row, left to right, and on to the next page. Each part reaches a little into its neighbors, so a balloon cut at its edge shows whole in the next one. The grid stays from page to page, in place of the panels found, until `0` shows the page whole and brings the panels back. The footer says `part 3 of 6`.

By default `]` goes straight from the last panel of a page to the first of the next. **Comics: ] and [ show a new page whole before its panels** (**K** on page 5 of F12, `comic_page_first` in the file) shows each new page whole first, to see it before reading it: past the last panel, `]` shows the next page whole and the next `]` its first panel, and `[` goes back the same way.

### Two pages side by side

When the viewer is wider than it is high, a comic shows as the printed one lies open: the cover alone, then pages 2 and 3, 4 and 5, the even one on the left, since a drawing often runs across the two. A page wider than it is high (a double page) shows alone in the middle, as the cover does, and the next page starts a pair again; so does a page that the comic's `ComicInfo.xml` marks as a double page. The footer says `pages 4–5 of 24`.

- **Space, PgUp and the arrows** turn two pages at a time, and `g` shows the pair that holds the page.
- **The zoom, `W`, the mouse and the grid** take the two pages as one picture, and **`]`** goes through the panels of the left page and then those of the right one. A page of the pair with no panels found counts as one panel, the whole page, so `]` shows it alone before going on; with a grid, each page is cut.
- **A narrower viewer** shows one page, the one that was on the left; a wider one, the pair that holds it again.
- **Which pages go together** depends on which are double pages: Xylem reads the start of every page beforehand to know it. A solid 7z learns it as it goes through, and a RAR as each page is read, so the pairs after a double page may change once its size is known.

**Two pages side by side in comics** (**J** on page 5 of F12, `reader_spread` in the file) turns it off: one page at a time, whatever the size of the viewer.

### A manga, from right to left

A manga is read from right to left: the pages turn to the left, the page read first is on the right of a pair, and the panels of a row are read from the right. A comic whose `ComicInfo.xml` says so (`Manga` set to `YesAndRightToLeft`) opens that way; for the many that say nothing, **`M`** reads the comic from right to left, and `M` again from left to right. The footer then says `right to left`.

- **The pairs** are the same (the cover alone, then 2 and 3), with the page read first on the right.
- **`]` and `[`, Space and PgUp** follow the order it is read in: from the top down, and from the right in a row of panels; on two pages, the right one first. The grid goes the same way.
- **The arrows turn:** ← goes to the next page and → to the one before, since the pages turn to the left.
- **Kept with `R`:** in a comic remembered, the way chosen with `M` is kept with its page, and comes back when it opens again. In one not remembered it lasts until the comic closes.

### Where you stopped, and the report

**`R`** remembers where the reading of the comic stops, as for a book: opened again, it goes back to that page (unless you have already turned some), and `R` again forgets it. With **Keep the time spent reading**, the time read and the sessions are kept too, and the comic is marked finished once its last page shows; a comic has no words, so there is no speed and no time left. A comic is known by a hash of its bytes and its size, never by its name: moved or renamed, it is the same comic. Its name, from its `ComicInfo.xml` (the series and its number, or the title), is kept only with **Keep the titles of the books**. All of it is in `reading.toml`, with the books (see [Ebooks](#ebooks)).

**`I`** shows a report on the comic in place of the pages, and `I` again goes back to them:

- what the comic is in (ZIP, TAR, 7z, solid or not, or RAR and the program that reads it), how many pages it has and what was left out;
- the page on the screen, its name in the comic and its format;
- what is kept of the reading, and the time read;
- what its `ComicInfo.xml` says: title, series and number, volume, year, writer, penciller, publisher and page count. A page count that does not match the pages found is pointed out, and so is a comic that says it is read from right to left (a manga). The report also says which way the comic is read, and why.

The pages that `ComicInfo.xml` marks as double pages count only when it lists as many pages as the comic has, since its order is that of whoever wrote it. It is read as the parts of a book are: up to 1 MiB, with no DTD and no entities of its own, only the fields above, each one cut short and with no control characters.

### In Autoview

Autoview shows the cover (the first page) as it shows any picture, within its limits: up to 16 MiB and 8 million pixels, and only as far into the file as a preview goes (64 MiB of other entries before the cover, in a solid 7z). A larger cover, or a deeper one, says `V shows it as a comic`, and so does a comic in RAR: Autoview never runs the program that reads it. The pages are turned only with `V`.

### What is read, and how fast

A comic in ZIP, in TAR or in a 7z that is not solid goes straight to each page. In a solid 7z (the default of 7-Zip) a page is only reached by decompressing the ones before it, so Xylem goes through the comic once, forward, and keeps the pages it passes as they are in the file, up to 256 MiB: going on is quick, and so is going back to a page kept, but a jump far ahead waits for the pages before it, and going back past what is kept reads the comic again from its start. A compressed TAR (`.tar.gz` and the like) is not read as a comic.

A comic is read only from a file on this disk: one inside an archive or on a remote machine says to copy it here first, and Autoview shows its bytes. Like every file, it is taken as hostile: nothing is extracted to the disk, the names in it are only names of entries, never paths, each page is read up to 64 MiB and decoded within the limits of the viewer's pictures, and every text that comes from it reaches the screen with no control characters.

### Comics in RAR

Many `.cbz` files are RAR inside, and `.cbr` files almost always are. Xylem does not read RAR itself: there is no RAR reader in Rust that can be trusted, and the one in C++ is not linked into Xylem. A RAR is read only by a program you name, one that takes the commands of 7-Zip: **Program that reads comics in RAR** (**I** on page 5 of F12, `rar_reader` in the file), for example `7z`. It is empty by default, and then no program runs: the viewer says the comic is in RAR and where to name the program, and shows its bytes. The 7-Zip of Debian and Ubuntu reads RAR only with the package `7zip-rar` (`sudo apt install 7zip-rar`); without it, the note says so.

The program runs in a process of its own, with no input and an empty password, so it never waits for you. What it gives is read up to the limit of a page, it has a minute to answer, and it is stopped when its page is left behind. The names it gives are taken only as names of entries in the comic.

**Each page starts the program again**, which opens the RAR again, and in a solid RAR each page decompresses all the ones before it. The next pages are read while you read the one on the screen, so turning them in order does not wait; a jump far ahead does. It is here only because the author likes comics very much.

## PDF

`V` on a PDF shows its pages as a comic's are shown, with what a document needs besides: its contents, the labels of its pages, its links, a search through all its text, the text alone, and the pages turned, without their margins, or dark. A file is a PDF by its first bytes (`%PDF-` within the first 1024), whatever its name. In a terminal that draws pictures the pages show with every pixel; in any other terminal a page of text in half blocks cannot be read, so the PDF opens on its text, and `T` shows the pages.

| Key | What it does |
|---|---|
| Space, PgDn | the next page; on a page enlarged, down it first, and the next page at its bottom |
| PgUp, Backspace | the page before; on a page enlarged, up it first. Right after a jump (the contents, a link, `g`), Backspace goes back to where you were |
| ← → | the page before and the next, while the page shows whole |
| Home, End | the first and the last page |
| `g` | a page by its number, its label (`iv`, `A-3`) or a share of the PDF (`40%`) |
| Tab | the contents: ↑↓ choose, letters narrow the list, Enter goes, Esc closes |
| `]` `[` | the next and the previous chapter |
| `/` `\` | search forward and back through the whole PDF |
| `}` `{` | the next and the previous match |
| `T` | the text of the PDF; again, the pages |
| `W` | the page as wide as the screen |
| `+` `-` `1` | larger, smaller, a pixel of the page to a pixel of the screen |
| `0` | the page whole again |
| a drag with the mouse | that part of the page alone, as large as fits; a click, the page whole |
| a click on a link | the page it leads to |
| `>` `<` | the pages a quarter turn clockwise, and back |
| `X` | the white margins cut; again, the page whole |
| `N` | night: the colors turned over; again, as printed |
| `M` | read from right to left; again, from left to right |
| `R` | remember where the reading stops; again, forget it |
| `I` | the report on the PDF; again, the pages |
| Esc | close |

The footer says `page 4 of 320`, or `page iv (4 of 320)` when the page has a label other than its number, `pages 4–5 of 320` on two pages, and what is on: `width`, the size in percent, `turned 90°`, `margins cut`, `night`.

### The pages

- **Each page is drawn at the size it shows at**, and the next pages are drawn while you read the one on the screen, as a comic's are read ahead. To enlarge it, a page is drawn whole with up to 24 million pixels, so the zoom stays sharp up to about five times the size of the screen.
- **`>` and `<`** turn every page of the PDF a quarter turn, on top of the turn a page has of its own, for a scan lying on its side. With `R`, the turn is kept with the page.
- **`X`** cuts the white margins of each page: the page is drawn small once, and what is not white, with 2% around it, is what shows. Each page is cut as it is, so even and odd pages may differ. A blank page is not cut.
- **`N`** turns the colors over: white paper goes black and black letters light, and the pictures turn too. It lasts until the PDF closes.
- **Two pages side by side**, `W`, the zoom and the mouse are those of comics (see [Two pages side by side](#two-pages-side-by-side)). Which pages go together comes from the PDF when it says (`/PageLayout`): `TwoPageLeft` and `TwoColumnLeft` pair them from the first (1–2, 3–4); the others, and a PDF that says nothing, leave the first alone, as in a printed book. A PDF that says it is read from right to left (`/Direction /R2L`) opens as a manga does, and `M` turns it, as in comics. A PDF has no panels and no grid: `]` and `[` are its chapters.

### Contents, labels and links

- **Tab** shows the contents of the PDF in place of the page, the item of the page on the screen marked. An item that leads to no page is listed, and Enter on it does nothing. A PDF without contents says `This PDF has no contents`.
- **`]` and `[`** go to the next and the previous item of the contents, in the order of the pages, at any level.
- **The labels** are the names a PDF gives its pages: `i`, `ii` for a preface, `A-1` for an appendix. The footer shows them, and `g` takes them without regard to case; of two pages with the same label, `g` goes to the first.
- **A click on a link** to a page of the PDF goes there, and Backspace comes back. A link to an address is never opened: the note shows the address (`Xylem opens no address`), to copy from the screen. Any other action (starting a program, JavaScript, sending a form) is never done, and the note says what it is.

### Searching, and the text

**`/`** and **`\`** search the whole PDF, forward and back from the page on the screen, with the rules of the viewer's search (see [Searching](#searching)), line by line. The text is read by a process of its own, so the pages still turn meanwhile; the note says `Searching page 120 of 320 (Esc stops)`, and Esc stops. A match is marked in yellow on its page, turned and cut as the page is, and **`}`** and **`{`** go to the next match and the one before. The search ends at the last page and at the first: it does not go round. A PDF of scanned pages has no text, and says `This PDF has no text (scanned pages?)`.

**`T`** shows the text of every page as one document, with a line `— page iv (4) —` between the pages; the search and the rest of the viewer's text keys work in it. `T` again goes back to the page it was pressed on. The text comes from the letters the page draws: ligatures become their letters, any white space one space, and a word cut with a hyphen at the end of a line stays cut. The text of up to 64 MiB of pages is kept; past it, the pages farthest from the last one read again when needed.

### Passwords

Most PDFs said to be protected only restrict printing and copying, and open with no question. One that needs a password asks for it at the bottom of the screen: what is typed shows as dots and is not kept in the history of the prompts. Three wrong passwords, or Esc, show its bytes. The password is kept only while the PDF is open, never on the disk, not even in `reading.toml`.

### Where you stopped, and the report

**`R`** remembers where the reading stops, as for a comic: the page, and the turn of `>` and `<`. A PDF is known by a hash of the start of its bytes and its size, never by its name. Its title, from the PDF's own `/Title`, is kept only with **Keep the titles of the books**.

**`I`** shows a report on the PDF in place of the pages, and `I` again goes back to them:

- its version, its pages, the size of the first one in millimeters and inches, the page on the screen;
- its contents, its labels, how its pages go together and which way it is read;
- how many pages have no text, among those whose text was read (by `T` or a search);
- what it says of itself: title, author, subject, keywords, creator, producer, dates;
- how it is encrypted (RC4 or AES, and how many bits), whether a password was asked, and what its owner does not allow (printing, changing, copying, notes and forms);
- what a PDF can do and Xylem never does: JavaScript (in its names, on opening, in the actions of its pages), programs to start, files inside it (with the size each one declares), forms (XFA too), and the links that go outside, with their addresses;
- how many times the file was changed after it was written: each change is added to the end of the file, so a PDF signed and then changed shows pages other than the ones signed;
- how the process that reads it is shut in;
- what is kept of the reading, and the time read.

The pages are looked through for the report for 2 seconds at most; past that, the report says that only the first pages were seen.

### In Autoview

Autoview shows the first page, drawn small (8 million pixels at most), by a process of its own with 2 seconds to open the PDF and 2 more to draw it. A PDF that needs a password, one that takes longer, and one over 128 MiB show their bytes, with a note that ends `V shows it as a PDF`. The pages are turned only with `V`.

### What is read, and the limits

A PDF is read by hayro, a reader written in Rust, in a process apart (`xy --pdf-worker`), since a PDF is taken as hostile: its compressed streams have no limit of their own, and a page may take as long as it likes to draw.

- **Shut in, on Linux:** once the PDF is open, the process shuts itself in before it reads a byte of it. Landlock takes away every right on files (and, on newer kernels, on the network and on signals to other processes), and seccomp lets through only the calls the reader makes: reading the PDF and the requests, writing the answers, memory never executable. Any other call kills the process, and the page says `the reader tried something it may not do, and was stopped`. The report (`I`) says how the reader is shut in. If a PDF stops that way on every page, `sandbox = false` in the configuration file leaves the process free (see [Configuration](configuration.md)).
- **Memory:** the process has 2 GiB. On Linux and the BSDs the kernel refuses it more; on Windows, a job object does; on macOS the process watches itself and ends past it.
- **Time:** 10 seconds to open the PDF and 10 to draw a page. Esc closes the viewer at once, and stops what is being drawn.
- **When the process ends badly** (out of memory, out of time, failed), the page says why, and the next page starts it again. Three times in a row, or a file that changed meanwhile, and the PDF is given up.
- **The file:** up to 512 MiB, which the process reads whole, and up to a million pages. Only from this disk: a PDF inside an archive or on a remote machine says to copy it here first, and shows its bytes.
- **What comes back** from the process is checked before it is used: the sizes of the pictures, the counts, the places of the links and of the letters. Every text of the PDF (titles, labels, addresses, the text of the pages) reaches the screen with no control characters.
- **Not done:** filling in forms, notes, JavaScript, reading the text of scanned pages (OCR), and PDFs encrypted with a method hayro does not read.

## Executables

An executable, a library or an object file opens as a report, whatever its name: ELF (Linux, BSD), PE (Windows `.exe`, `.dll`, `.sys`, also .NET) and Mach-O (macOS, also universal binaries with several architectures). It is told by its first bytes, never by its name. The report says:

- what it is (executable, library, object, core dump), for what machine, 32 or 64 bits, its entry point, and its interpreter, subsystem or minimum system;
- **protections**, each one `yes` or `no`, with `⚠` where it is missing: on ELF, PIE, a stack that does not run code (NX), RELRO (full or partial), the stack canary, FORTIFY and the library paths (RPATH, RUNPATH: a relative one or one in `/tmp` is marked); on PE, ASLR, high-entropy ASLR, DEP, Control Flow Guard; on Mach-O, PIE and an executable stack;
- **signature**: whether there is one and how big. It is **not verified**, and the report says so;
- **signs** of something hidden: a section of high entropy (packed or encrypted), the name of a packer (UPX...), data after the last section (an overlay, where installers and some malware keep data), a section both writable and executable, an entry point outside every executable section;
- **identity**: build ID, debug link, UUID, PDB path, the compiler, the Go version; the build date of a PE, which the linker writes and can be anything;
- the libraries it needs, and the lists of sections, segments, imports, exports and symbols, of up to 2,000 rows each.

Nothing is run or loaded to make the report: not even `ldd`, which runs the program in some cases. The file is read by a process of its own (`xy --report-worker`), one for each file, with a ceiling on its memory and shut in on Linux as the image's is; if it ends badly the bytes show, and the note says why. `H` shows the bytes, and comes back. A file bigger than the read limit is read only where the report needs it, 256 MiB at most in all; Autoview reports on the start it read, and says it may miss things.

## Certificates and keys

A certificate, a chain or bundle of them, a certificate request (CSR), a revocation list (CRL), a private or public key, an OpenSSH key, `authorized_keys` and `known_hosts` open as a report. PEM is read in a file named for it (`.pem`, `.crt`, `.cer`, `.key`, `.csr`, `.crl`, `.pub`...) or with no extension (`id_ed25519`); DER in a `.der`, `.cer`, `.crt`, `.crl` or `.csr` that is one whole DER value. A PEM block inside source code or a document leaves that file as it is.

- **A certificate:** its subject and issuer (and whether it is self-signed), serial, validity with the days left (expired, not valid yet, or expiring within 30 days are marked `⚠`), public key (RSA under 2048 bits and DSA are marked), signature (MD5 and SHA-1 are marked), names (a punycode name `xn--` is pointed out), key usage, extended key usage, whether it is a CA, the addresses of its CRL and authority information, an unknown critical extension (marked), and its SHA-256 fingerprint.
- **Several certificates:** the report says whether they are in order, each one issued by the next, checked by their names and key identifiers only. **No signature is verified here**, and the report says so.
- **A private key:** only its kind and size (RSA 2048 bits, EC P-256, PKCS#8 encrypted with PBES2...) and, for OpenSSH, whether it is encrypted and its fingerprint. Its numbers are never shown in the report. In Autoview, a private key shows this report, never its text, so it does not appear on the screen just by passing over it; `T` in the viewer shows the text.
- **Public keys, `authorized_keys` and `known_hosts`:** one row per key, with its kind and size, its SHA-256 fingerprint as `ssh-keygen -l` writes it, and its comment. A `command=` option is marked, since it changes what the key allows; a hashed host shows as such.

Nothing is fetched: the addresses of a CRL or OCSP are only shown. The blocks are read by a process of its own (`xy --report-worker`), shut in on Linux, which is sent the bytes and opens no file. Before any parser sees a block, its nesting (at most 64 levels) and lengths are checked; a file has at most 1,000 blocks of 64 KiB each. PKCS#12 (`.p12`, `.pfx`) and PGP keys are not read.

## Torrents

A `.torrent` file opens as a report of what it would download: its name, the total size and the number of files, the size and number of its pieces, when and by what it was made, its comment, its info hash (the SHA-1 of its `info` part, which is what names the torrent to a tracker; for version 2, the SHA-256 too), its trackers and web seeds, and its files with the size of each, up to 5,000 of them. **H** shows the bytes.

Nothing is downloaded, and no tracker is asked: the addresses are only shown. A path of the torrent that would leave the folder of the download (a part that is `..`, empty, or has a slash) is counted, and the report says how many there are, since a program that trusts such paths writes elsewhere. The file is read by the process of the reports (`xy --report-worker`), shut in on Linux, with no recursion, at most 64 levels of nesting, and ceilings on what is kept; one cut in the middle shows what was read and says so. Magnet links and the resume files of each program are not read.

## Linux packages

A Debian package (`.deb`, `.udeb`, `.ddeb`), an RPM (`.rpm`) and an Arch Linux package (`.pkg.tar.zst`, `.pkg.tar.xz`, `.pkg.tar.gz`, `.pkg.tar.bz2`) open as a report, with **V** and in Autoview. The package is only read: nothing is installed, extracted or run.

- the summary: name, version, architecture, who made it, size, description, license and address;
- **Warnings**, or `Nothing flagged.`, the strong ones first: a file that is setuid or setgid or that anyone can write, a name that climbs out with `..` or is not UTF-8, a link that leaves the package, a device node, a file in a place that changes how the system behaves (`/etc/sudoers.d`, `/etc/pam.d`, `/etc/ld.so.preload`, the lists of package sources), triggers, an install script or metadata file that appears more than once (the last copy is the one that counts, and the one shown) or is a link, and an Arch `.INSTALL` outside the package's metadata (pacman runs it). Any install script is listed too. `Nothing flagged.` says only that these checks found nothing: no package is called safe; when only part of the package was read, it says `Nothing flagged in what was read (see Reading).`;
- **Scripts**: each install script (`postinst`, `%post`, an Arch `.INSTALL`...) shown as text, up to 1 MiB each. It is never run;
- **Triggers** and **Relations** (depends, conflicts, provides...);
- **Files**: a table with Mode, Owner, Size, Path and Link. `!` marks a flagged file and `(config)` a configuration file;
- the **Signature** (RPM only): what the package says about it. It is **shown and never verified**, and the report says so;
- the **Changelog**, where the package has one;
- **Reading**: what was read and what was not.

`H` shows the bytes, and comes back.

**What V reads.** The report appears at once. For a `.deb` and an Arch package, the modes and owners of the files are then read from the data part, in the background, up to 60 s and 2 GiB decompressed: the header says it is reading, **Esc** stops it, and the report says where it stopped. An RPM keeps everything in its header, so there is nothing to wait for. Autoview reads only the start of the package, says so, and suggests **V**.

In the [Scan](views.md), the **Packages** category lists a package with any install script or a strong warning. Each step of its reading stops after 10 s, so a compressed Arch package, which is unpacked and then listed, may take twice that; **Esc** stops it. A package inside an archive is read from memory in the same two steps. A package whose reading stops before it shows anything goes to **Not analysed**.

## Logs

A log opens as text, with the colors of its levels, and the footer says `Log`. A file is a log by its name (`.log`, `.out`, `.err`, a rotated one like `app.log.1` or `app.log.2.gz`, `syslog`, `messages`, `kern.log`) or by its contents: most of its first lines start with a date and time (`2026-11-16 10:00`, `[2026-11-16 ...`, or syslog's `Nov 16 10:00:00`).

- **Levels:** the first level word in the first 120 columns of a line, in any case, gives its color: errors (`ERROR`, `ERR`, `FATAL`, `CRIT`, `PANIC`...) in red, warnings (`WARN`, `WARNING`) in yellow, `DEBUG` and `TRACE` dimmed. Syslog's `<n>` at the start of a line counts too, and so does the level of a log in JSON (`"level":"error"`). A line with no level, like a stack trace, takes the one before it. `C` turns the colors off.
- **ANSI colors:** the colors a program wrote into its log (`ESC [31m`) are shown as colors, and their sequences are taken out of the text. Any other sequence is dropped, since it could move the cursor or write to the clipboard (OSC 52), and the header counts them, as in `[ANSI: 3 removed]`. `H` still shows the bytes as they are, and a search looks at the text without the sequences. In a file over 16 MiB, read through a window, the sequences are shown as `·`, as in any text, and the colors are those of the levels.
- **Following:** with the last line on the screen (End), new lines come in as the program writes them, and the screen stays at the end; the header says `[FOLLOW]`. The file is looked at every half second, also on a network share. Moving up, or searching, stops it; End takes it up again. With a filter (`&`), the new lines go through it. If the file shrank or changed instead of growing (rotated or rewritten), the header says `(the file changed: R reloads)`, and nothing is read until R. A compressed log is not followed.

## Patches

A `.patch` or `.diff`, or any text that starts like one (`diff --git`, or `---`, `+++` and `@@`), opens as text with the colors of a patch. The Git diff (Ctrl+D) is shown the same way. The header sums it up, as in `[12 files, +340 −98]`, and the footer says where the top of the screen is: `3/12 src/viewer.rs @@ 2/5`.

| Key | Action |
|---|---|
| `]` `[` | next or previous file |
| `}` `{` | next or previous hunk |
| `Tab` | the list of the files, with `+` and `−` for each; letters narrow it, `Enter` goes to one |

Some changes do more than change lines, and are easy to miss in a quick read. They are shown in red, and the header counts them as `to check`:

- a file that becomes executable (`100755`), a symbolic link (`120000`) or a submodule (`160000`);
- a path that is absolute, climbs out with `..`, goes into `.git` (a hook is code that Git runs), or has control, text direction or invisible characters (a name such as `invoice‮fdp.exe` hides its real extension).

The header also counts:

- `look unchanged`: a removed line and an added one that differ only in what cannot be seen, such as spaces, `\r`, invisible characters, or letters that look alike (a Cyrillic `а` for a Latin `a`). The pair is shown in yellow;
- `hunks with wrong counts`: a hunk whose `@@` line does not match its lines. The index follows the lines that are there, never the counts;
- `whitespace`: added lines with a space at the end, or a space before a tab in the indentation, as `git diff --check` reports.

A `git format-patch` series shows each message in the list, by its subject. Nothing is ever applied. In a file over 16 MiB, read through a window, the colors stay, but there is no index: `]`, `}` and Tab say so.

## Text direction controls

Some invisible characters change the direction of the text and can make code look different from what it really says (Trojan Source, CVE-2021-42574). The viewer never hides them: each one appears as a red `·`, and the header says how many there are.

## Text encoding

Xylem finds the encoding by itself, in this order: a decompressed file first, then a BOM (UTF-8, UTF-16 LE or BE), then UTF-16 without a BOM, then UTF-8. A file that is none of these is old text: Xylem guesses CP850 (DOS, Western Europe) or Windows-1252 by counting accented letters. Windows `.reg` exports are UTF-16 and open as plain text.

**O** shows the file in the next encoding: UTF-8, CP850, Windows-1252, CP437, Windows-1251, KOI8-R, UTF-16 LE, UTF-16 BE, and back to UTF-8. The footer says which one, and the header shows its name when it is not UTF-8. If you pick UTF-16 on a file that opened in hex, it switches to text. Your choice stays after you edit the file and come back.

To always use one encoding for old text files instead of the guess, set `legacy_charset` to `cp850`, `cp1252` or `cp437` (**K** on page 2 of the [configuration](configuration.md)). The default is `auto`.

## The data inspector

In hex, `I` turns the data inspector on: a box that says what the bytes at a cursor are as numbers and as dates, the questions a hex dump leaves to mental arithmetic. `I` again, or Esc, turns it off.

The cursor starts at the first byte on the screen and is marked in its two digits and in its character at the right. The arrows move it a byte and a row, Page Up and Page Down a screen, Home and End to the ends of the file; every other key does what it does in hex. When the view moves without it (the wheel, a search, a jump to an offset) the cursor comes along, in the same column.

The title of the box is the offset of the cursor, in hexadecimal and in decimal. Each row is one reading of the bytes that start there, in little-endian and in big-endian order:

| Row | What it reads |
|---|---|
| `8 bits` | the byte: decimal (and signed, when negative), hexadecimal, binary, and its character when it is printable ASCII |
| `16 bits`, `32 bits` | an integer, and what it is signed when negative |
| `64 bits`, `64 signed` | the same eight bytes, unsigned and signed |
| `Float 32`, `Float 64` | a floating point number |
| `Unix time 32` | seconds since 1970 |
| `Unix time 64` | seconds since 1970, or milliseconds (`(ms)`) when the seconds are no date |
| `FILETIME` | a date of Windows: periods of 100 ns since 1601 |

Dates are in UTC, and only from 1601 to 9999: any other value shows `—`, as a value does when the file ends before its last byte. The box stands at the bottom of the bytes and moves to the top when the cursor is there; a screen too small for it does not show it.

## The text inside a binary file

In a file that is not text (an executable, a picture, a database, an Office document, a file of unknown kind), `H` after the dump shows only the runs of text found among its bytes, as the `strings` command does, and the frame says `STRINGS`. It is where a version, a path, an address, a message or a name kept inside a program can be read without running it.

```
000003ab   /lib64/ld-linux-x86-64.so.2
000020c1   __gmon_start__
0004a310 w Could not open the file
```

Each row is a run of 4 characters or more and the offset, in hexadecimal, where it starts in the file. A run is text of one byte a character or UTF-8, so accented text shows; a `w` marks a run kept as UTF-16, two bytes a character, as the programs of Windows keep theirs. A run longer than 100 characters goes on in the next row, with its own offset.

- **`F`, `B`, `/`** search the runs, and `Space` goes to the next one found.
- **`g`** asks for an offset and goes to the run that holds it, or the first after it.
- **`H`** goes back to the view the file opened in; from there `H` shows hex at the offset of the run that was at the top, to see the bytes around it. `D` goes to the dump.

A file of text has no such step in `H`: its runs would be the text itself.

Nothing in the file is interpreted: the bytes are only looked at. Control characters and those that change the direction of the text end a run and are never shown. At most the first 64 MiB of the file are looked at, within the time the viewer has for a file, and up to 500,000 runs are kept; when it stops before the end, the note says how much was looked at.

## Big files

With **V**, a file on disk bigger than 16 MiB is not loaded: the viewer keeps the lines near the screen, about 2,000 of them, and reads the others from the file as it moves, without holding the screen. A line not read yet shows as `…` for a moment. The file has no size limit this way, and the memory used does not grow with it.

- **The lines are counted in the background.** The footer shows `Line 1 of 1,234,567+ (counting…)` and then the total. **End** and **g** go to any line already counted. Esc stops the count, and what was counted stays.
- **The search** (`F`, `B`, `/`, `\`, Space) goes over the file in the background: the footer shows `Searching... line 1,200,000 (Esc stops)`, and the screen goes to the match when it is found.
- **The line filter** (`&`) goes over the whole file in the background, and the lines appear as they are found, up to 1,000,000 of them. Esc stops it and keeps what was found.
- **Hex** (`H`) reads the bytes where the screen is, and its search goes over the file too.
- **Another encoding** (`O`) reads the lines again; with UTF-16 they are counted again, since a line ends elsewhere.
- **No syntax colors and no rendered Markdown**: both read a text from its start.
- **A line longer than 1 MiB** is cut on screen, ending in `…`; the hex shows all of it.
- **If the file changes** while it is open, the header says `(the file changed: R reloads)`, and **R** reads it again and goes back to the line it was at.
- **A Batch** (`Ctrl+B`) over the text still reads the file into memory, up to the size limit below, and says so when that is not all of it.

To reach a line the viewer notes where every 256th line starts, about 8 bytes for every 256 lines, only in memory. The text direction controls are counted over the whole file as the lines are (in UTF-8), and the header shows how many were found so far.

A compressed file, an entry of an archive, a file on a remote machine and Autoview are not read this way: there is no jumping inside them, so they follow the size limit below.

## Size limit

For those, and for the files up to 16 MiB, the viewer reads only the beginning of a file too big, and the header says `(showing first N MiB)`. How much it reads is the `viewer_max_size` option (**L** on page 2 of the [configuration](configuration.md)): `auto`, `16`, `64`, `256` or `1024` (MiB). With `auto`, the default, the limit is 1/32 of the machine's RAM, never less than 16 MiB and never more than 256 MiB (it is 16 MiB when the RAM cannot be read). The configuration screen shows the value in use, for example `auto (256 MiB)`.

Two cases do not follow it. Autoview always reads 1 MiB. A file on a remote machine (SFTP) is read at most up to 16 MiB, because Esc cannot cancel that read.

A bigger limit costs memory and time: with `1024`, a compressed text that unpacks to that much takes roughly 2 GiB of RAM. Very short lines cost more than their bytes, because each line has its own bookkeeping, and so do tabs and hidden direction controls: the viewer keeps lines up to about twice the size limit in memory, and past that the header says `(showing first N lines)`. A log of ordinary lines (about 100 bytes) is never cut by this.

## Compressed files

Files ending in `.gz`, `.xz`, `.zst` or `.bz2` open decompressed, as text. Xylem looks at the first bytes of the file, not at its name, and opens one level only: a `.gz` inside a `.gz` stays compressed. The header says `gzip → N bytes` (the format and the size after decompression).

Decompression has limits. The viewer reads up to the size limit, takes at most 3 s and uses at most 64 MiB of memory for the xz dictionary or the zstd window. In Autoview the limits are 1 MiB, 100 ms and 16 MiB. When the output or the time limit is hit, the header says `(showing first N bytes decompressed)`. A note tells what happened:

- `decompression stopped after 3 s` (100 ms in Autoview)
- `compressed data truncated or corrupt`
- `needs more than 64 MiB of memory to decompress` (16 MiB in Autoview, with ` (V to view)` when V's 64 MiB may be enough)

The note goes away at the first key, but the header keeps the problem: `(truncated or corrupt)`, `(incomplete: …)` when the memory limit stopped decompression partway, or `(not decompressed: …)` when nothing could be decompressed (the raw bytes are then shown in hex).

Autoview shows the note in its title. In hex mode (`H`) you see the decompressed bytes. Colors follow the name without the compression extension: `app.rs.gz` is colored as Rust.

For a `.tar.gz` (or `.tar.xz`...) the note says `TAR archive: Alt+F5 opens it as a folder`.

To see the raw compressed bytes, turn off `viewer_decompress` (**J** on page 2 of the [configuration](configuration.md)).

## Table mode

Spreadsheets, CSV, DBF, SQLite and Parquet open as a grid, with a SQL filter: see [Tables](tables.md).

See also: [searching the tagged files](search.md).
