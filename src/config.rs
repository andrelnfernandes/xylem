//! Configuration file (`~/.config/xylem/config.toml`), color themes and
//! the date and number formats. The configuration screen (F12) saves here.

use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::RwLock;

use ratatui::style::Color;
use serde::Deserialize;

use crate::charset::Charset;
use crate::keymap::Keymap;
use crate::model::sort::{Sort, SortKey};
use crate::pane::FileDisplay;

/// Commented example, printed by `xy --default-config`. The values are the
/// defaults: a file with only this is the same as having no file.
pub const DEFAULT_CONFIG: &str = r##"# Xylem configuration: ~/.config/xylem/config.toml (or $XDG_CONFIG_HOME/xylem/)
# on Linux, %APPDATA%\xylem\config.toml on Windows. Everything is optional. The
# configuration screen (F12 inside Xylem) changes these values and keeps the comments.

# Theme: "classic" (white and yellow on blue), "dark", "light", "mono"
# (the terminal's own colors), "norton", "solarized", "gruvbox", "nord", "slate" (Windows
# Terminal style), "graphite" (macOS dark), "daylight" (macOS light) or
# "vivid" (strong colors, for presentations and screenshots), "tropical" (many
# warm colors on deep teal), "forest" (shades of green) or "ocean" (shades of
# blue, from midnight to azure).
theme = "classic"

[options]
# Editor for the E key. Empty: $VISUAL, $EDITOR, editor or vi (notepad on
# Windows).
editor = ""
# Open the editor (E) inside Xylem's frame instead of handing over the screen.
editor_in_frame = true
# Pass Xylem's active color theme to the editor (vi/vim/nvim and framed editors).
editor_theme = true
# Let E edit binary files (with binary_editor, [editors].binary or the first
# terminal hex editor found: hexedit, heh, bvi, dhex). Off by default since
# 0.12.0: a hex editor writes over the bytes of the file with no way back.
# The viewer shows them and writes nothing (V, then H).
edit_binary = false
# Hex / binary editor for the E key on binary files. Empty: [editors].binary
# or auto-detected (hexedit, heh, bvi, dhex).
binary_editor = ""
# Language of the help screen (F1, L switches while open) and `xy --man`:
# "auto" (from $LC_ALL / $LANG), "en", "pt", "es"...
help_language = "auto"
# Program for the O key (open with the default program). Empty: xdg-open
# (open on macOS, start on Windows).
opener = ""
# Dates: "yyyy-mm-dd", "dd/mm/yyyy" or "mm/dd/yyyy".
date_format = "yyyy-mm-dd"
# Numbers: "1,234", "1.234", "1 234" or "1234".
number_format = "1,234"
# Show hidden files and directories (those starting with a dot).
show_hidden = true
# Enter in the files window views the file (instead of going back to the tree).
enter_views = false
# Syntax colors for source code and scripts in the viewer (C toggles them).
syntax_highlight = true
# Soft wrap long lines in the viewer (W toggles it while viewing).
viewer_wrap = false
# Show line numbers in the text viewer (# or L toggles them while viewing).
viewer_line_numbers = false
# Show .gz/.xz/.zst/.bz2 files decompressed in the viewer.
viewer_decompress = true
# Charset of files that are not UTF-8 or UTF-16 (O in the viewer changes the current file's codepage):
# "auto" (guess CP850 or Windows-1252), "cp850", "cp1252" or "cp437".
legacy_charset = "auto"
# Largest part of a file the viewer reads (V): "auto" (1/32 of the RAM, from
# 16 to 256 MiB), "16", "64", "256" or "1024" (MiB). Remote files: at most 16.
viewer_max_size = "auto"
# Ebooks (EPUB) in the viewer, read as a book: the width of the text column
# in cells (0: the whole window), centered.
reader_width = 70
# Paragraphs of a book: "book" (touching, the first row indented) or "block"
# (a blank row between them).
reader_paragraphs = "book"
# Stretch the rows of a paragraph to the width of the column.
reader_justify = false
# Pictures inside the lines of a book and figures between its paragraphs, with
# the terminal's graphics. Off: the book is text, and A still opens each picture.
reader_pictures = true
# Ebooks in pages: the fonts Y goes through, after the book's own and Noto
# Serif. Each is a family's name, found with fc-match (fontconfig, on Linux
# and the BSDs), or the path of a .ttf, .otf or .ttc file. Example:
# ["Literata", "~/fonts/Inter.ttf"]. Read by the book's process, shut in, as
# hostile as the book's own fonts. Over SSH, the server's fonts.
book_fonts = []
# Program that reads comics in RAR (.cbr, or a .cbz that is a RAR inside), in a
# process of its own: it must take the commands of 7-Zip, such as "7z" (with the
# RAR codec: the package 7zip-rar on Debian and Ubuntu). Empty: no program is
# run, and comics in RAR are not read. Much slower than the readers built into
# Xylem (each page runs the program again); here only because the author likes
# comics very much.
rar_reader = ""
# Comics, PDFs and ebooks in pages: two pages side by side, as the printed comic
# open, when the viewer is wider than it is high (the cover, and a double page,
# alone in the middle).
reader_spread = true
# Comics: ] and [, going from panel to panel, show a new page whole before its
# first panel (or, going back, before its last). Off: straight to the panel.
comic_page_first = false
# PDFs, books in pages and tables (SQLite, Parquet, spreadsheets): the
# processes that read them shut in by the kernel on Linux (Landlock and
# seccomp): each can read its file and answer, and nothing else. Off only to
# get past a file that stops with "tried something it may not do", until a
# version that lets that call through. With it off, or where the kernel does
# not enforce the seccomp filter, Autoview leaves SQLite, Parquet, ODS and XLS
# to V. Was `pdf_sandbox`, which is still read.
sandbox = true
# Words per minute, for the time left in a chapter and in the book.
reading_wpm = 250
# With R in a book or a comic (remember where the reading stopped), also keep
# the time spent reading it: sessions, speed (books only), how far it went.
# Kept only for those remembered, in reading.toml in Xylem's state folder,
# known by a hash.
reading_stats = false
# Minutes without a key after which the reading clock stops.
reading_idle = 3
# Keep the titles and authors of the books remembered, for a list of them in
# the report (I) of any book. Off, reading.toml says nothing of what you read.
reading_titles = false
# The Scan (Alt+V, S): the most files whose contents it reads (executables,
# Office documents, patches). The others are listed as not analysed.
scan_max_files = 10000
# Icons and glyphs in file lists and the directory tree: "none" (classic
# plain text) or "nerd-fonts" (requires a Nerd Font terminal font from
# https://www.nerdfonts.com, e.g. FiraCode or JetBrainsMono Nerd Font).
icons = "none"
# Color file names by type: archives, images, audio and video, documents,
# code and data, each in a color of the theme. false: the classic look.
type_colors = true
# Window borders: "theme" (rounded in nord, gruvbox, slate, graphite,
# daylight and vivid, straight in the others), "plain" or "rounded".
borders = "theme"
# The name in block letters for two seconds at start (any key closes it).
splash = true
# Seconds in the clock at the top right (the dates in the lists never have them).
clock_seconds = false
# Once a day, ask the website for the latest version of Xylem and say when a
# newer one is out (only the version number is fetched, through curl; nothing
# about you is sent). With no value, Xylem asks at the first start.
# check_updates = true
# Pictures in the viewer: "auto" draws them with the graphics of the terminal
# where it has them (Kitty's protocol in Kitty and Ghostty; iTerm2's protocol
# or Sixel where the terminal says it has one, as Windows Terminal, foot,
# WezTerm and iTerm2 do) and in half blocks elsewhere; "blocks" always in
# half blocks, and the terminal is never asked what it has. "kitty", "iterm2"
# and "sixel" take that way whatever the terminal says: for one that has it
# and does not say so (the terminal of VS Code, with its images turned on,
# draws Sixel). `xy --graphics` prints what the terminal answers.
pictures = "auto"
# Where a picture is drawn in characters (no graphics in the terminal, or
# pictures = "blocks"): "half" is the half block, two pixels a cell, each in
# its own color. "sextants" (two by three little blocks a cell) and "octants"
# (two by four) show finer shapes, in two colors a cell: better for drawings
# and diagrams than for photographs. Only for a terminal that draws those
# characters itself (no terminal can be asked): octants in Kitty, Ghostty,
# foot and the terminals of GNOME; sextants also in Alacritty, WezTerm and
# Windows Terminal. Elsewhere they come from the font, which may not have
# them.
blocks = "half"
# The mouse: the wheel, clicks on the tree, the lists and the footer's keys.
# With it on, the terminal selects text with Shift+drag (Option+drag in iTerm2).
mouse = false
# Initial mode of the files window (Alt+F changes it while running): "names"
# (several columns), "names_size" (columns with size), "details" (one
# column with size, date and permissions), "owner" (size, owner and group,
# permissions), "type" (what each file is, as the `file` command says) or
# "long_names" (one column, names only).
file_display = "details"
# Initial file sort order: "name", "ext", "date" or "size"
# (Alt+S changes it while running).
sort = "name"
sort_descending = false
# Ask before quitting.
confirm_quit = true
# Send deleted files to the system trash / Recycle Bin instead of deleting
# them permanently.
delete_to_trash = false
# Alt+T in the fuzzy find (|) tags every match, also those past the 500 the
# list shows. Off, it tags only what the list shows. On, files you never saw
# can end up tagged, and then copied, moved or deleted with the tagged ones.
fuzzy_tag_all = false
# To confirm a Prune (Alt+P), type: "prune" (the word PRUNE),
# "name" (the directory name) or "y".
prune_confirmation = "prune"
# Duplicates (Alt+D): files smaller than this many bytes are not listed.
duplicates_min_size = 1024
# Duplicates: folders with these names are not looked into, and what holds them
# is never called a copy of another folder.
duplicates_ignore = [".git", "node_modules"]
# Index (Alt+N and words()): folders and files left out of the index.
# Big folders that change all the time (.git, target, node_modules) and
# secrets (.env, *.key, *.pem, id_rsa, id_ed25519) are left out by default.
# WARNING: removing secret patterns copies credentials and keys into the index!
index_ignore = [".git", "target", "node_modules", ".ssh", ".gnupg", ".env", "*.key", "*.pem", "id_rsa", "id_ed25519"]
# Alt+C / Alt+M (copy/move tagged files with their paths): from where each
# file's path is recreated at the destination (F7 changes it at the prompt):
# "full" (from the root of the disk, as in ZTreeWin), "tree" (from the root
# of Xylem's tree), "current" (from the current directory, its name included)
# or "relative" (only what is below the current directory).
copy_paths = "full"
# Don't keep entries starting with "@" in the history (useful for commands
# with passwords in eXecute; the "@" is stripped before running).
history_skip_at = false
# Compare: dates up to 2 seconds apart are equal (FAT/exFAT).
compare_ignore_2s = true
# Compare: a difference of exactly 1 hour counts as equal (daylight saving).
compare_ignore_1h = false
# Re-read the current directory by itself when another program changes it.
auto_refresh = true
# Git commands (Ctrl+G) and each file's Git status in the file list. Not in
# XTree or ZTreeWin, so off by default; needs the git program.
git = false
# Folders whose Git repositories you trust. Every other repository is treated as
# hostile: Xylem's Git never runs what it names (hooks, filters, external diffs),
# since a downloaded or extracted folder brings its own .git. Inside these
# folders, walking in is enough for Git to run all of that, so never extract or
# download anything from others into them. Example: ["~/projects", "/work/code"].
git_trusted = []
# Colors of the built-in terminal (Alt+X): "native" (the colors of the
# terminal Xylem runs in), "xylem" (background and text of Xylem's theme),
# "solarized", "gruvbox", "nord", "dracula" or "one_dark".
terminal_theme = "native"
# The built-in terminal keeps a shell history of its own, apart from your
# other terminals' (in ~/.local/state/xylem/, e.g. bash_history; in fish, the
# "xylem" session). Takes effect when the shell starts.
terminal_history = true

# Individual colors, on top of the theme. Values: names ("yellow",
# "lightblue", "darkgray"...), "#rrggbb" or an index from 0 to 255.
# Names: background, text, border, active_border, key, dim, highlight,
# highlight_text, inactive_highlight, error, message, tagged, executable,
# symlink, special, bar_low, bar_mid, bar_high (the bars of Alt+K Percent
# and Alt+U, by share: up to 10%, up to 40%, more), and the colors of file
# types: archive, image, media, document, code, data.
[colors]
# key = "yellow"
# background = "#1e1e2e"

# Keys: "key" = "command". Keys: letters, "F1".."F12", "enter",
# "esc", "tab", "space", "plus", "minus", arrows ("up"...), "pageup"...,
# with "ctrl+" and/or "alt+" in front. "none" disables the key.
# Commands: see the list with F1 inside Xylem; the names are those in the
# source file keymap.rs (view, copy, copy_tagged, copy_tagged_paths,
# move_tagged, relog, compare, execute...).
[keys.any]
# "ctrl+r" = "relog"
# "f3" = "view"

[keys.tree]

[keys.files]
# "enter" = "view"

# Editor for the E key by file name, the first match winning: name patterns
# (as in Filespec) and a command, with %f for the file (or at the end). An
# empty command is the usual editor. "binary" is for the other binary files,
# which E does not open in a text editor.
[editors]
# "*.png *.jpg *.jpeg" = "gimp %f"
# binary = "hexedit"

# Player for the P key by file name, the first match winning: name patterns
# and a command, to which the file is added at the end. Run without a shell,
# inside Xylem's frame. Audio files with no pattern go to "mpv --no-video"
# when mpv is installed.
[players]
# "*.mid *.midi" = "timidity"
"##;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub theme: String,
    pub options: Options,
    pub colors: HashMap<String, String>,
    pub keys: Keys,
    pub editors: crate::editors::Table,
    pub players: crate::editors::Table,
}

/// Key remaps: `[keys.any]` applies in both windows, `[keys.tree]` and
/// `[keys.files]` only in one of them (and take priority).
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Keys {
    pub any: HashMap<String, String>,
    pub tree: HashMap<String, String>,
    pub files: HashMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: "classic".into(),
            options: Options::default(),
            colors: HashMap::new(),
            keys: Keys::default(),
            editors: Default::default(),
            players: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    /// Editor for the E key; empty uses the environment variables.
    pub editor: String,
    /// Open the editor (E) inside Xylem's frame.
    pub editor_in_frame: bool,
    /// Apply Xylem's active theme to the editor (vi/vim/nvim and framed editors).
    pub editor_theme: bool,
    /// Allow editing binary files with E.
    pub edit_binary: bool,
    /// Hex / binary editor for E on binary files; empty auto-detects (`hexedit`, `heh`, `bvi`, `dhex`).
    pub binary_editor: String,
    /// Language of the help (F1) and `xy --man`: `"auto"` or an ISO code (`"en"`, `"pt"`, `"es"`, ...).
    pub help_language: String,
    /// Program for the O key; empty uses xdg-open (open on macOS, start on Windows).
    pub opener: String,
    pub date_format: DateFormat,
    pub number_format: NumberFormat,
    pub show_hidden: bool,
    pub enter_views: bool,
    /// Syntax colors in the viewer (C toggles them while viewing).
    pub syntax_highlight: bool,
    /// Soft wrap in the viewer (W toggles while viewing).
    pub viewer_wrap: bool,
    /// Line numbers in the text viewer (# / L toggles while viewing).
    pub viewer_line_numbers: bool,
    /// Show .gz/.xz/.zst/.bz2 files decompressed in the viewer and in
    /// Autoview (F12, J); off shows their raw bytes.
    pub viewer_decompress: bool,
    /// Charset of viewer files that are not UTF-8 or UTF-16.
    pub legacy_charset: LegacyCharset,
    /// Largest part of a file the viewer reads.
    pub viewer_max_size: ViewerMaxSize,
    /// Ebooks: the width of the text column, in cells (0: the whole window).
    pub reader_width: u16,
    /// Ebooks: paragraphs indented and touching, or parted by a blank row.
    pub reader_paragraphs: Paragraphs,
    /// Ebooks: the rows of a paragraph stretched to the column.
    pub reader_justify: bool,
    /// Ebooks: their pictures inside the lines and between the paragraphs,
    /// with the terminal's graphics; off, every picture is a line of text.
    pub reader_pictures: bool,
    /// Ebooks in pages: the families `Y` goes through (names or paths).
    pub book_fonts: Vec<String>,
    /// Comics in RAR: the program that reads them (see `viewer::comic`);
    /// empty, none runs and they are not read.
    pub rar_reader: String,
    /// Comics: two pages side by side on a screen wider than high.
    pub reader_spread: bool,
    /// Comics: `]` and `[` show a new page whole before its panels.
    pub comic_page_first: bool,
    /// The processes that read PDFs, books and tables shut in by the kernel
    /// (Linux). `pdf_sandbox` is its name before the tables had a process.
    #[serde(alias = "pdf_sandbox")]
    pub sandbox: bool,
    /// Ebooks: words per minute, for the time left.
    pub reading_wpm: u16,
    /// Ebooks: keep the time spent reading the books remembered with R.
    pub reading_stats: bool,
    /// Ebooks: minutes without a key before the reading clock stops.
    pub reading_idle: u16,
    /// Ebooks: keep the titles of the books remembered, for a list of them.
    pub reading_titles: bool,
    /// The Scan (Alt+V): the most files whose contents it reads.
    pub scan_max_files: u32,
    /// Icons and glyphs (Nerd Fonts).
    pub icons: IconStyle,
    /// File names colored by type.
    pub type_colors: bool,
    /// Window borders: as the theme says, straight or rounded.
    pub borders: Borders,
    /// The start screen with the name, for two seconds.
    pub splash: bool,
    /// Seconds in the clock of the header.
    pub clock_seconds: bool,
    /// The mouse (docs/plans/mouse.md).
    pub mouse: bool,
    /// How the viewer draws a picture (docs/plans/viewer-images-kitty.md).
    pub pictures: Pictures,
    /// The characters of a picture drawn without the terminal's graphics
    /// (docs/plans/terminal-graphics-plan.md).
    pub blocks: Blocks,
    /// Look for a new version once a day; `None`: not asked yet
    /// (docs/plans/update-check.md).
    pub check_updates: Option<bool>,
    /// Initial mode of the files window (Alt+F changes it while running).
    pub file_display: FileDisplay,
    /// Initial file sort order.
    pub sort: SortKey,
    pub sort_descending: bool,
    pub confirm_quit: bool,
    /// Send deleted files to the system trash / Recycle Bin.
    pub delete_to_trash: bool,
    /// Alt+T in the fuzzy find tags every match, not only the 500 shown.
    pub fuzzy_tag_all: bool,
    /// What to type to confirm a Prune.
    pub prune_confirmation: PruneConfirm,
    /// Duplicates: files smaller than this are not listed.
    pub duplicates_min_size: u64,
    /// Duplicates: names of folders left out.
    pub duplicates_ignore: Vec<String>,
    /// Index: names and patterns of folders and files left out.
    pub index_ignore: Vec<String>,
    /// Alt+C / Alt+M: initial path mode.
    pub copy_paths: CopyPaths,
    pub history_skip_at: bool,
    pub compare_ignore_2s: bool,
    pub compare_ignore_1h: bool,
    pub auto_refresh: bool,
    /// Git menu (Ctrl+G) and status markers in the file list.
    pub git: bool,
    /// Folders whose repositories may run what they name; every other is hostile.
    pub git_trusted: Vec<String>,
    /// Colors of the built-in terminal (Alt+X).
    pub terminal_theme: TerminalTheme,
    /// The built-in terminal's shell keeps its own history.
    pub terminal_history: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            editor: String::new(),
            editor_in_frame: true,
            editor_theme: true,
            edit_binary: false,
            binary_editor: String::new(),
            help_language: "auto".into(),
            opener: String::new(),
            date_format: DateFormat::Iso,
            number_format: NumberFormat::Comma,
            show_hidden: true,
            enter_views: false,
            syntax_highlight: true,
            viewer_wrap: false,
            viewer_line_numbers: false,
            viewer_decompress: true,
            legacy_charset: LegacyCharset::Auto,
            viewer_max_size: ViewerMaxSize::Auto,
            reader_width: 70,
            reader_paragraphs: Paragraphs::Book,
            reader_justify: false,
            reader_pictures: true,
            book_fonts: Vec::new(),
            rar_reader: String::new(),
            reader_spread: true,
            comic_page_first: false,
            sandbox: true,
            reading_wpm: 250,
            reading_stats: false,
            reading_idle: 3,
            reading_titles: false,
            scan_max_files: 10_000,
            icons: IconStyle::None,
            type_colors: true,
            borders: Borders::Theme,
            splash: true,
            clock_seconds: false,
            mouse: false,
            pictures: Pictures::Auto,
            blocks: Blocks::Half,
            check_updates: None,
            file_display: FileDisplay::Details,
            sort: SortKey::Name,
            sort_descending: false,
            confirm_quit: true,
            delete_to_trash: false,
            fuzzy_tag_all: false,
            prune_confirmation: PruneConfirm::Prune,
            duplicates_min_size: 1024,
            duplicates_ignore: vec![".git".into(), "node_modules".into()],
            index_ignore: crate::index::DEFAULT_INDEX_IGNORE
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            copy_paths: CopyPaths::Full,
            history_skip_at: false,
            compare_ignore_2s: true,
            compare_ignore_1h: false,
            auto_refresh: true,
            git: false,
            git_trusted: Vec::new(),
            terminal_theme: TerminalTheme::Native,
            terminal_history: true,
        }
    }
}

impl Options {
    pub fn initial_sort(&self) -> Sort {
        Sort {
            key: self.sort,
            descending: self.sort_descending,
            path_first: false,
        }
    }

    /// The values as they are in the file, for saving.
    fn entries(&self) -> Vec<(&'static str, toml_edit::Value)> {
        use toml_edit::Value;
        let s = |v: &str| Value::from(v);
        let mut entries = vec![
            ("editor", s(&self.editor)),
            ("editor_in_frame", Value::from(self.editor_in_frame)),
            ("editor_theme", Value::from(self.editor_theme)),
            ("edit_binary", Value::from(self.edit_binary)),
            ("binary_editor", s(&self.binary_editor)),
            ("help_language", s(&self.help_language)),
            ("opener", s(&self.opener)),
            ("date_format", s(self.date_format.as_str())),
            ("number_format", s(self.number_format.as_str())),
            ("show_hidden", Value::from(self.show_hidden)),
            ("enter_views", Value::from(self.enter_views)),
            ("syntax_highlight", Value::from(self.syntax_highlight)),
            ("viewer_wrap", Value::from(self.viewer_wrap)),
            ("viewer_line_numbers", Value::from(self.viewer_line_numbers)),
            ("viewer_decompress", Value::from(self.viewer_decompress)),
            ("legacy_charset", s(self.legacy_charset.as_str())),
            ("viewer_max_size", s(self.viewer_max_size.as_str())),
            ("reader_width", Value::from(i64::from(self.reader_width))),
            ("reader_paragraphs", s(self.reader_paragraphs.as_str())),
            ("reader_justify", Value::from(self.reader_justify)),
            ("reader_pictures", Value::from(self.reader_pictures)),
            (
                "book_fonts",
                Value::Array(self.book_fonts.iter().map(String::as_str).collect()),
            ),
            ("rar_reader", s(&self.rar_reader)),
            ("reader_spread", Value::from(self.reader_spread)),
            ("comic_page_first", Value::from(self.comic_page_first)),
            ("sandbox", Value::from(self.sandbox)),
            ("reading_wpm", Value::from(i64::from(self.reading_wpm))),
            ("reading_stats", Value::from(self.reading_stats)),
            ("reading_idle", Value::from(i64::from(self.reading_idle))),
            ("reading_titles", Value::from(self.reading_titles)),
            (
                "scan_max_files",
                Value::from(i64::from(self.scan_max_files)),
            ),
            ("icons", s(self.icons.as_str())),
            ("type_colors", Value::from(self.type_colors)),
            ("borders", s(self.borders.as_str())),
            ("splash", Value::from(self.splash)),
            ("clock_seconds", Value::from(self.clock_seconds)),
            ("mouse", Value::from(self.mouse)),
            ("pictures", s(self.pictures.as_str())),
            ("blocks", s(self.blocks.as_str())),
            ("file_display", s(self.file_display.as_str())),
            ("sort", s(self.sort.as_str())),
            ("sort_descending", Value::from(self.sort_descending)),
            ("confirm_quit", Value::from(self.confirm_quit)),
            ("delete_to_trash", Value::from(self.delete_to_trash)),
            ("fuzzy_tag_all", Value::from(self.fuzzy_tag_all)),
            ("prune_confirmation", s(self.prune_confirmation.as_str())),
            (
                "duplicates_min_size",
                Value::from(self.duplicates_min_size.min(i64::MAX as u64) as i64),
            ),
            (
                "duplicates_ignore",
                Value::Array(self.duplicates_ignore.iter().map(String::as_str).collect()),
            ),
            (
                "index_ignore",
                Value::Array(self.index_ignore.iter().map(String::as_str).collect()),
            ),
            ("copy_paths", s(self.copy_paths.as_str())),
            ("history_skip_at", Value::from(self.history_skip_at)),
            ("compare_ignore_2s", Value::from(self.compare_ignore_2s)),
            ("compare_ignore_1h", Value::from(self.compare_ignore_1h)),
            ("auto_refresh", Value::from(self.auto_refresh)),
            ("git", Value::from(self.git)),
            (
                "git_trusted",
                Value::Array(self.git_trusted.iter().map(String::as_str).collect()),
            ),
            ("terminal_theme", s(self.terminal_theme.as_str())),
            ("terminal_history", Value::from(self.terminal_history)),
        ];
        // Not asked yet stays out of the file, so the question comes.
        if let Some(check) = self.check_updates {
            entries.push(("check_updates", Value::from(check)));
        }
        entries
    }

    pub fn formats(&self) -> Formats {
        Formats {
            date: self.date_format,
            number: self.number_format,
        }
    }
}

/// A closed-list option: the text in the file and the next one in the list
/// (the configuration screen cycles through them).
pub trait Choice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn as_str(self) -> &'static str;

    fn next(self) -> Self {
        let i = Self::ALL.iter().position(|&c| c == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum DateFormat {
    #[default]
    #[serde(rename = "yyyy-mm-dd")]
    Iso,
    #[serde(rename = "dd/mm/yyyy")]
    Dmy,
    #[serde(rename = "mm/dd/yyyy")]
    Mdy,
}

impl Choice for DateFormat {
    const ALL: &'static [Self] = &[DateFormat::Iso, DateFormat::Dmy, DateFormat::Mdy];
    fn as_str(self) -> &'static str {
        match self {
            DateFormat::Iso => "yyyy-mm-dd",
            DateFormat::Dmy => "dd/mm/yyyy",
            DateFormat::Mdy => "mm/dd/yyyy",
        }
    }
}

impl DateFormat {
    /// chrono format, with time.
    pub fn pattern(self) -> &'static str {
        match self {
            DateFormat::Iso => "%Y-%m-%d %H:%M",
            DateFormat::Dmy => "%d/%m/%Y %H:%M",
            DateFormat::Mdy => "%m/%d/%Y %H:%M",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum NumberFormat {
    #[default]
    #[serde(rename = "1,234")]
    Comma,
    #[serde(rename = "1.234")]
    Dot,
    #[serde(rename = "1 234")]
    Space,
    #[serde(rename = "1234")]
    Plain,
}

impl Choice for NumberFormat {
    const ALL: &'static [Self] = &[
        NumberFormat::Comma,
        NumberFormat::Dot,
        NumberFormat::Space,
        NumberFormat::Plain,
    ];
    fn as_str(self) -> &'static str {
        match self {
            NumberFormat::Comma => "1,234",
            NumberFormat::Dot => "1.234",
            NumberFormat::Space => "1 234",
            NumberFormat::Plain => "1234",
        }
    }
}

impl NumberFormat {
    pub fn separator(self) -> Option<char> {
        match self {
            NumberFormat::Comma => Some(','),
            NumberFormat::Dot => Some('.'),
            NumberFormat::Space => Some(' '),
            NumberFormat::Plain => None,
        }
    }

    /// The decimal mark that goes with the separator: a comma where the dot
    /// or a space groups the thousands (`1.234,5`, `1 234,5`).
    pub fn decimal(self) -> char {
        match self {
            NumberFormat::Dot | NumberFormat::Space => ',',
            NumberFormat::Comma | NumberFormat::Plain => '.',
        }
    }
}

/// `n` with its digits in groups of three, `separator` between them.
pub fn group_digits(n: u64, separator: Option<char>) -> String {
    let digits = n.to_string();
    let Some(sep) = separator else {
        return digits;
    };
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// `v` with one decimal, written with `mark`: `12.5` or `12,5`.
pub fn one_decimal_with(v: f64, mark: char) -> String {
    let text = format!("{v:.1}");
    if mark == '.' {
        text
    } else {
        text.replace('.', &mark.to_string())
    }
}

/// `v` with one decimal, in the configured number format.
pub fn one_decimal(v: f64) -> String {
    one_decimal_with(v, formats().number.decimal())
}

/// A date and time to the second, in the configured date order, with the
/// time zone: for the information screens.
pub fn full_time_pattern() -> String {
    format!("{}:%S %z", formats().date.pattern())
}

/// Colors of the built-in terminal (Alt+X). The palettes themselves are in
/// `term.rs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalTheme {
    /// The colors of the terminal Xylem runs in.
    #[default]
    Native,
    /// Background and text of Xylem's theme; the 16 colors stay the terminal's.
    /// "xt" is the name from before Xylem was called Xylem.
    #[serde(alias = "xt")]
    Xylem,
    Solarized,
    Gruvbox,
    Nord,
    Dracula,
    OneDark,
}

impl Choice for TerminalTheme {
    const ALL: &'static [Self] = &[
        TerminalTheme::Native,
        TerminalTheme::Xylem,
        TerminalTheme::Solarized,
        TerminalTheme::Gruvbox,
        TerminalTheme::Nord,
        TerminalTheme::Dracula,
        TerminalTheme::OneDark,
    ];
    fn as_str(self) -> &'static str {
        match self {
            TerminalTheme::Native => "native",
            TerminalTheme::Xylem => "xylem",
            TerminalTheme::Solarized => "solarized",
            TerminalTheme::Gruvbox => "gruvbox",
            TerminalTheme::Nord => "nord",
            TerminalTheme::Dracula => "dracula",
            TerminalTheme::OneDark => "one_dark",
        }
    }
}

/// Alt+C / Alt+M: from where each file's path is recreated at the
/// destination (F7 changes it at the prompt). The first three are
/// ZTreeWin's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyPaths {
    /// From the root of the disk: `/home/me/proj/src/a.rs` → `dest/home/me/proj/src/a.rs`.
    #[default]
    Full,
    /// From the root of Xylem's tree (not in ZTreeWin).
    Tree,
    /// From the current directory, its own name included: `dest/src/a.rs`.
    Current,
    /// Only what is below the current directory: `dest/a.rs`.
    Relative,
}

impl Choice for CopyPaths {
    const ALL: &'static [Self] = &[
        CopyPaths::Full,
        CopyPaths::Tree,
        CopyPaths::Current,
        CopyPaths::Relative,
    ];
    fn as_str(self) -> &'static str {
        match self {
            CopyPaths::Full => "full",
            CopyPaths::Tree => "tree",
            CopyPaths::Current => "current",
            CopyPaths::Relative => "relative",
        }
    }
}

/// How the paragraphs of a book are set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Paragraphs {
    /// Touching, the first row of each indented, as printed books are.
    #[default]
    Book,
    /// Parted by a blank row, with no indent.
    Block,
}

impl Choice for Paragraphs {
    const ALL: &'static [Self] = &[Paragraphs::Book, Paragraphs::Block];
    fn as_str(self) -> &'static str {
        match self {
            Paragraphs::Book => "book",
            Paragraphs::Block => "block",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PruneConfirm {
    /// The word PRUNE.
    #[default]
    Prune,
    /// The directory name.
    Name,
    /// Just Y.
    Y,
}

impl Choice for PruneConfirm {
    const ALL: &'static [Self] = &[PruneConfirm::Prune, PruneConfirm::Name, PruneConfirm::Y];
    fn as_str(self) -> &'static str {
        match self {
            PruneConfirm::Prune => "prune",
            PruneConfirm::Name => "name",
            PruneConfirm::Y => "y",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LegacyCharset {
    /// Guess between CP850 and Windows-1252.
    #[default]
    Auto,
    Cp850,
    Cp1252,
    Cp437,
}

impl LegacyCharset {
    /// The fixed charset, or `None` to guess.
    pub fn fallback(self) -> Option<Charset> {
        match self {
            LegacyCharset::Auto => None,
            LegacyCharset::Cp850 => Some(Charset::Cp850),
            LegacyCharset::Cp1252 => Some(Charset::Cp1252),
            LegacyCharset::Cp437 => Some(Charset::Cp437),
        }
    }
}

impl Choice for LegacyCharset {
    const ALL: &'static [Self] = &[
        LegacyCharset::Auto,
        LegacyCharset::Cp850,
        LegacyCharset::Cp1252,
        LegacyCharset::Cp437,
    ];
    fn as_str(self) -> &'static str {
        match self {
            LegacyCharset::Auto => "auto",
            LegacyCharset::Cp850 => "cp850",
            LegacyCharset::Cp1252 => "cp1252",
            LegacyCharset::Cp437 => "cp437",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum ViewerMaxSize {
    /// 1/32 of the RAM, from 16 to 256 MiB.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "16")]
    Mib16,
    #[serde(rename = "64")]
    Mib64,
    #[serde(rename = "256")]
    Mib256,
    #[serde(rename = "1024")]
    Mib1024,
}

impl ViewerMaxSize {
    /// The limit in bytes; `total_ram` is the machine's RAM, if known.
    pub fn bytes(self, total_ram: Option<u64>) -> u64 {
        const MIB: u64 = 1 << 20;
        match self {
            ViewerMaxSize::Auto => {
                total_ram.map_or(16 * MIB, |ram| (ram / 32).clamp(16 * MIB, 256 * MIB))
            }
            ViewerMaxSize::Mib16 => 16 * MIB,
            ViewerMaxSize::Mib64 => 64 * MIB,
            ViewerMaxSize::Mib256 => 256 * MIB,
            ViewerMaxSize::Mib1024 => 1024 * MIB,
        }
    }
}

impl Choice for ViewerMaxSize {
    const ALL: &'static [Self] = &[
        ViewerMaxSize::Auto,
        ViewerMaxSize::Mib16,
        ViewerMaxSize::Mib64,
        ViewerMaxSize::Mib256,
        ViewerMaxSize::Mib1024,
    ];
    fn as_str(self) -> &'static str {
        match self {
            ViewerMaxSize::Auto => "auto",
            ViewerMaxSize::Mib16 => "16",
            ViewerMaxSize::Mib64 => "64",
            ViewerMaxSize::Mib256 => "256",
            ViewerMaxSize::Mib1024 => "1024",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum IconStyle {
    /// Classic plain-text (no glyphs/icons).
    #[default]
    #[serde(rename = "none")]
    None,
    /// Nerd Fonts icons (requires a Nerd Font terminal font).
    #[serde(rename = "nerd-fonts")]
    NerdFonts,
}

impl Choice for IconStyle {
    const ALL: &'static [Self] = &[IconStyle::None, IconStyle::NerdFonts];
    fn as_str(self) -> &'static str {
        match self {
            IconStyle::None => "none",
            IconStyle::NerdFonts => "nerd-fonts",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Borders {
    /// Rounded in the modern themes, straight in the classic ones.
    #[default]
    #[serde(rename = "theme")]
    Theme,
    #[serde(rename = "plain")]
    Plain,
    #[serde(rename = "rounded")]
    Rounded,
}

impl Choice for Borders {
    const ALL: &'static [Self] = &[Borders::Theme, Borders::Plain, Borders::Rounded];
    fn as_str(self) -> &'static str {
        match self {
            Borders::Theme => "theme",
            Borders::Plain => "plain",
            Borders::Rounded => "rounded",
        }
    }
}

/// How the viewer draws a picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Pictures {
    /// With the terminal's graphics where it has them, else in half blocks.
    #[default]
    #[serde(rename = "auto")]
    Auto,
    /// Always in half blocks; the terminal is never asked what it has.
    #[serde(rename = "blocks")]
    Blocks,
    /// Kitty's protocol with placeholder cells, whatever the terminal is
    /// known as. Only in the file: F12 goes between the two above.
    #[serde(rename = "kitty")]
    Kitty,
    /// iTerm2's image protocol, whether the terminal says it has it or not.
    #[serde(rename = "iterm2")]
    Iterm2,
    /// Sixel, whether the terminal lists it or not (the terminal of VS Code
    /// draws it and does not).
    #[serde(rename = "sixel")]
    Sixel,
}

/// The characters a picture is drawn in where the terminal's graphics do
/// not draw it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Blocks {
    /// `▀`: two pixels a cell, each in its own color.
    #[default]
    #[serde(rename = "half")]
    Half,
    /// Two by three little blocks a cell, in two colors (Unicode 13).
    #[serde(rename = "sextants")]
    Sextants,
    /// Two by four little blocks a cell, in two colors (Unicode 16).
    #[serde(rename = "octants")]
    Octants,
}

impl Choice for Blocks {
    const ALL: &'static [Self] = &[Blocks::Half, Blocks::Sextants, Blocks::Octants];
    fn as_str(self) -> &'static str {
        match self {
            Blocks::Half => "half",
            Blocks::Sextants => "sextants",
            Blocks::Octants => "octants",
        }
    }
}

impl Blocks {
    pub fn grid(self) -> crate::graphics::Grid {
        match self {
            Blocks::Half => crate::graphics::Grid::Half,
            Blocks::Sextants => crate::graphics::Grid::Sextant,
            Blocks::Octants => crate::graphics::Grid::Octant,
        }
    }
}

impl Choice for Pictures {
    const ALL: &'static [Self] = &[Pictures::Auto, Pictures::Blocks];
    fn as_str(self) -> &'static str {
        match self {
            Pictures::Auto => "auto",
            Pictures::Blocks => "blocks",
            Pictures::Kitty => "kitty",
            Pictures::Iterm2 => "iterm2",
            Pictures::Sixel => "sixel",
        }
    }
}

impl Choice for FileDisplay {
    const ALL: &'static [Self] = &[
        FileDisplay::Names,
        FileDisplay::NamesSize,
        FileDisplay::Details,
        FileDisplay::Owner,
        FileDisplay::Type,
        FileDisplay::LongNames,
    ];
    fn as_str(self) -> &'static str {
        match self {
            FileDisplay::Names => "names",
            FileDisplay::NamesSize => "names_size",
            FileDisplay::Details => "details",
            FileDisplay::Owner => "owner",
            FileDisplay::Type => "type",
            FileDisplay::LongNames => "long_names",
        }
    }
}

impl Choice for SortKey {
    const ALL: &'static [Self] = &[SortKey::Name, SortKey::Ext, SortKey::Date, SortKey::Size];
    fn as_str(self) -> &'static str {
        match self {
            SortKey::Name => "name",
            SortKey::Ext => "ext",
            SortKey::Date => "date",
            SortKey::Size => "size",
        }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        Some(crate::platform::config_dir()?.join("config.toml"))
    }

    pub fn parse(text: &str) -> Result<Config, String> {
        let config: Config = toml::from_str(text).map_err(|e| e.message().to_string())?;
        Theme::from_config(&config)?;
        Keymap::from_config(&config.keys, &config.options)?;
        crate::editors::Editors::from_config(&config.editors)?;
        crate::players::Players::from_config(&config.players)?;
        Ok(config)
    }

    /// Reads the user's file. With no file, the defaults apply; on error,
    /// too, and the error is returned along so it can be shown.
    pub fn load() -> (Config, Option<String>) {
        let Some(path) = Self::path() else {
            return (Config::default(), None);
        };
        Self::load_from(&path)
    }

    pub fn load_from(path: &Path) -> (Config, Option<String>) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return (Config::default(), None);
            }
            Err(e) => return (Config::default(), Some(format!("{}: {e}", path.display()))),
        };
        match Self::parse(&text) {
            Ok(c) => (c, None),
            Err(e) => (
                Config::default(),
                Some(format!("Config error in {}: {e}", path.display())),
            ),
        }
    }

    /// Saves the theme and options to `path`, keeping the rest of the file
    /// (comments, colors, keys) as is. With no file, starts from the
    /// commented example.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => DEFAULT_CONFIG.to_string(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut doc: toml_edit::DocumentMut = text
            .parse()
            .map_err(|e| format!("cannot update {}: {e}", path.display()))?;
        doc["theme"] = toml_edit::value(self.theme.as_str());
        if !doc.contains_table("options") {
            doc["options"] = toml_edit::table();
        }
        let options = doc["options"]
            .as_table_mut()
            .ok_or("[options] is not a table")?;
        // A key written under its name of before takes the one of now, where
        // it is: both in the file would be the same option twice.
        if !options.contains_key("sandbox")
            && let Some((key, item)) = options.remove_entry("pdf_sandbox")
        {
            let renamed = toml_edit::Key::new("sandbox").with_leaf_decor(key.leaf_decor().clone());
            options.insert_formatted(&renamed, item);
        }
        for (key, value) in self.options.entries() {
            match options.get_mut(key).and_then(|i| i.as_value_mut()) {
                // Replaces only the value: the comment above the line stays.
                Some(old) => {
                    let decor = old.decor().clone();
                    *old = value;
                    *old.decor_mut() = decor;
                }
                None => options[key] = toml_edit::Item::Value(value),
            }
        }
        write_atomic(path, doc.to_string().as_bytes())
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp)?;
    file.write_all(data)?;
    file.sync_all()?;
    std::fs::rename(&tmp, path)
}

/// UI colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub background: Color,
    pub text: Color,
    pub border: Color,
    pub active_border: Color,
    pub key: Color,
    pub dim: Color,
    pub highlight: Color,
    pub highlight_text: Color,
    pub inactive_highlight: Color,
    pub error: Color,
    pub message: Color,
    pub tagged: Color,
    pub executable: Color,
    pub symlink: Color,
    pub special: Color,
    /// The bars of Alt+K Percent and Alt+U, by how much of the whole they
    /// take: up to 10%, up to 40%, more.
    pub bar_low: Color,
    pub bar_mid: Color,
    pub bar_high: Color,
    /// File names by type (with `type_colors`).
    pub archive: Color,
    pub image: Color,
    pub media: Color,
    pub document: Color,
    pub code: Color,
    pub data: Color,
    /// Rounded window borders.
    pub rounded: bool,
    /// File names colored by type (the option `type_colors`).
    pub type_colors: bool,
}

/// A ready-made theme: name and how to build it.
type NamedTheme = (&'static str, fn() -> Theme);

/// The ready-made themes, in the order they appear in F4.
pub const THEMES: &[NamedTheme] = &[
    ("classic", Theme::classic),
    ("dark", Theme::dark),
    ("light", Theme::light),
    ("mono", Theme::mono),
    ("norton", Theme::norton),
    ("solarized", Theme::solarized),
    ("gruvbox", Theme::gruvbox),
    ("nord", Theme::nord),
    ("slate", Theme::slate),
    ("graphite", Theme::graphite),
    ("daylight", Theme::daylight),
    ("vivid", Theme::vivid),
    ("tropical", Theme::tropical),
    ("forest", Theme::forest),
    ("ocean", Theme::ocean),
];

const fn rgb(hex: u32) -> Color {
    Color::Rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Theme {
    pub fn classic() -> Self {
        Theme {
            background: Color::Blue,
            text: Color::White,
            border: Color::Cyan,
            active_border: Color::Yellow,
            key: Color::Yellow,
            dim: Color::LightBlue,
            highlight: Color::Cyan,
            highlight_text: Color::Black,
            inactive_highlight: Color::Gray,
            error: Color::LightRed,
            message: Color::LightYellow,
            tagged: Color::Yellow,
            executable: Color::LightGreen,
            symlink: Color::LightCyan,
            special: Color::LightMagenta,
            bar_low: Color::LightGreen,
            bar_mid: Color::Yellow,
            bar_high: Color::LightRed,
            archive: Color::LightRed,
            image: Color::LightMagenta,
            media: Color::Magenta,
            document: Color::Gray,
            code: Color::Cyan,
            data: Color::LightCyan,
            rounded: false,
            type_colors: true,
        }
    }

    pub fn dark() -> Self {
        Theme {
            background: Color::Black,
            text: Color::Gray,
            border: Color::DarkGray,
            active_border: Color::LightBlue,
            dim: Color::DarkGray,
            highlight: Color::Blue,
            highlight_text: Color::White,
            inactive_highlight: Color::DarkGray,
            document: Color::White,
            code: Color::LightBlue,
            ..Self::classic()
        }
    }

    pub fn light() -> Self {
        Theme {
            background: Color::White,
            text: Color::Black,
            border: Color::Blue,
            active_border: Color::Red,
            key: Color::Red,
            dim: Color::DarkGray,
            highlight: Color::LightCyan,
            highlight_text: Color::Black,
            inactive_highlight: Color::Gray,
            error: Color::Red,
            message: Color::Blue,
            tagged: Color::Magenta,
            executable: Color::Green,
            symlink: Color::Cyan,
            special: Color::Magenta,
            bar_low: Color::Green,
            bar_mid: rgb(0xb36b00),
            bar_high: Color::Red,
            archive: Color::Red,
            image: Color::Magenta,
            media: rgb(0x7b3fbf),
            document: rgb(0x555555),
            code: Color::Blue,
            data: rgb(0x00787a),
            rounded: false,
            type_colors: true,
        }
    }

    /// The terminal's own colors, with few highlights.
    pub fn mono() -> Self {
        Theme {
            background: Color::Reset,
            text: Color::Reset,
            border: Color::Reset,
            active_border: Color::Reset,
            key: Color::Reset,
            dim: Color::Reset,
            highlight: Color::Gray,
            highlight_text: Color::Black,
            inactive_highlight: Color::DarkGray,
            error: Color::Reset,
            message: Color::Reset,
            tagged: Color::Reset,
            executable: Color::Reset,
            symlink: Color::Reset,
            special: Color::Reset,
            bar_low: Color::Reset,
            bar_mid: Color::Reset,
            bar_high: Color::Reset,
            archive: Color::Reset,
            image: Color::Reset,
            media: Color::Reset,
            document: Color::Reset,
            code: Color::Reset,
            data: Color::Reset,
            rounded: false,
            type_colors: true,
        }
    }

    /// Like Norton Commander: blue with cyan text.
    pub fn norton() -> Self {
        Theme {
            text: Color::LightCyan,
            border: Color::LightCyan,
            active_border: Color::White,
            dim: Color::Cyan,
            document: Color::White,
            code: Color::Gray,
            data: Color::LightYellow,
            ..Self::classic()
        }
    }

    pub fn solarized() -> Self {
        Theme {
            background: rgb(0x002b36),
            text: rgb(0x839496),
            border: rgb(0x586e75),
            active_border: rgb(0xb58900),
            key: rgb(0xb58900),
            dim: rgb(0x586e75),
            highlight: rgb(0x268bd2),
            highlight_text: rgb(0xfdf6e3),
            inactive_highlight: rgb(0x073642),
            error: rgb(0xdc322f),
            message: rgb(0xcb4b16),
            tagged: rgb(0xd33682),
            executable: rgb(0x859900),
            symlink: rgb(0x2aa198),
            special: rgb(0x6c71c4),
            bar_low: rgb(0x859900),
            bar_mid: rgb(0xb58900),
            bar_high: rgb(0xdc322f),
            archive: rgb(0xcb4b16),
            image: rgb(0x6c71c4),
            media: rgb(0xd33682),
            document: rgb(0x93a1a1),
            code: rgb(0x268bd2),
            data: rgb(0x2aa198),
            rounded: false,
            type_colors: true,
        }
    }

    pub fn gruvbox() -> Self {
        Theme {
            background: rgb(0x282828),
            text: rgb(0xebdbb2),
            border: rgb(0x665c54),
            active_border: rgb(0xfabd2f),
            key: rgb(0xfabd2f),
            dim: rgb(0x928374),
            highlight: rgb(0x458588),
            highlight_text: rgb(0xfbf1c7),
            inactive_highlight: rgb(0x504945),
            error: rgb(0xfb4934),
            message: rgb(0xfe8019),
            tagged: rgb(0xd3869b),
            executable: rgb(0xb8bb26),
            symlink: rgb(0x8ec07c),
            special: rgb(0xd3869b),
            bar_low: rgb(0xb8bb26),
            bar_mid: rgb(0xfabd2f),
            bar_high: rgb(0xfb4934),
            archive: rgb(0xfe8019),
            image: rgb(0xd3869b),
            media: rgb(0xb16286),
            document: rgb(0xd5c4a1),
            code: rgb(0x83a598),
            data: rgb(0x8ec07c),
            rounded: true,
            type_colors: true,
        }
    }

    pub fn nord() -> Self {
        Theme {
            background: rgb(0x2e3440),
            text: rgb(0xd8dee9),
            border: rgb(0x4c566a),
            active_border: rgb(0x88c0d0),
            key: rgb(0xebcb8b),
            dim: rgb(0x616e88),
            highlight: rgb(0x5e81ac),
            highlight_text: rgb(0xeceff4),
            inactive_highlight: rgb(0x434c5e),
            error: rgb(0xbf616a),
            message: rgb(0xd08770),
            tagged: rgb(0xb48ead),
            executable: rgb(0xa3be8c),
            symlink: rgb(0x8fbcbb),
            special: rgb(0xb48ead),
            bar_low: rgb(0xa3be8c),
            bar_mid: rgb(0xebcb8b),
            bar_high: rgb(0xbf616a),
            archive: rgb(0xd08770),
            image: rgb(0xb48ead),
            media: rgb(0x9a86c9),
            document: rgb(0xe5e9f0),
            code: rgb(0x81a1c1),
            data: rgb(0x88c0d0),
            rounded: true,
            type_colors: true,
        }
    }

    /// In the style of Windows Terminal: the "Campbell" colors on a Windows
    /// 11 dark surface, with the accent blue for the selection.
    pub fn slate() -> Self {
        Theme {
            background: rgb(0x202020),
            text: rgb(0xcccccc),
            border: rgb(0x484848),
            active_border: rgb(0x60cdff),
            key: rgb(0x60cdff),
            dim: rgb(0x767676),
            highlight: rgb(0x0078d4),
            highlight_text: rgb(0xffffff),
            inactive_highlight: rgb(0x3a3a3a),
            error: rgb(0xe74856),
            message: rgb(0xf9f1a5),
            tagged: rgb(0xf9f1a5),
            executable: rgb(0x16c60c),
            symlink: rgb(0x61d6d6),
            special: rgb(0xb4009e),
            bar_low: rgb(0x16c60c),
            bar_mid: rgb(0xc19c00),
            bar_high: rgb(0xe74856),
            archive: rgb(0xf9a03f),
            image: rgb(0xd670d6),
            media: rgb(0xb4009e),
            document: rgb(0xf2f2f2),
            code: rgb(0x3b78ff),
            data: rgb(0x61d6d6),
            rounded: true,
            type_colors: true,
        }
    }

    /// In the style of macOS in dark mode: graphite gray and the system
    /// colors, with the accent blue for the selection.
    pub fn graphite() -> Self {
        Theme {
            background: rgb(0x1e1e1e),
            text: rgb(0xdddddd),
            border: rgb(0x48484a),
            active_border: rgb(0x0a84ff),
            key: rgb(0x409cff),
            dim: rgb(0x8e8e93),
            highlight: rgb(0x0058d0),
            highlight_text: rgb(0xffffff),
            inactive_highlight: rgb(0x464646),
            error: rgb(0xff453a),
            message: rgb(0xff9f0a),
            tagged: rgb(0xffd60a),
            executable: rgb(0x30d158),
            symlink: rgb(0x64d2ff),
            special: rgb(0xbf5af2),
            bar_low: rgb(0x30d158),
            bar_mid: rgb(0xffd60a),
            bar_high: rgb(0xff453a),
            archive: rgb(0xff9f0a),
            image: rgb(0xff375f),
            media: rgb(0xbf5af2),
            document: rgb(0xf5f5f7),
            code: rgb(0x0a84ff),
            data: rgb(0x66d4cf),
            rounded: true,
            type_colors: true,
        }
    }

    /// In the style of macOS in light mode.
    pub fn daylight() -> Self {
        Theme {
            background: rgb(0xffffff),
            text: rgb(0x1d1d1f),
            border: rgb(0xaeaeb2),
            active_border: rgb(0x007aff),
            key: rgb(0x0062cc),
            dim: rgb(0x8e8e93),
            highlight: rgb(0x0063e1),
            highlight_text: rgb(0xffffff),
            inactive_highlight: rgb(0x6e6e73),
            error: rgb(0xd70015),
            message: rgb(0xc93400),
            tagged: rgb(0xc93400),
            executable: rgb(0x248a3d),
            symlink: rgb(0x0071a4),
            special: rgb(0x8944ab),
            bar_low: rgb(0x248a3d),
            bar_mid: rgb(0xb36b00),
            bar_high: rgb(0xd70015),
            archive: rgb(0xc93400),
            image: rgb(0xd30f45),
            media: rgb(0x8944ab),
            document: rgb(0x3a3a3c),
            code: rgb(0x3634a3),
            data: rgb(0x007d76),
            rounded: true,
            type_colors: true,
        }
    }

    /// Strong colors on a deep indigo, for presentations, videos and
    /// screenshots: magenta selection, cyan and lime, a sun yellow for the
    /// keys; the bars of Alt+K and Alt+U go lime, yellow and coral.
    pub fn vivid() -> Self {
        Theme {
            background: rgb(0x1a1238),
            text: rgb(0xf4f1ff),
            border: rgb(0x6c5ce7),
            active_border: rgb(0x00e5ff),
            key: rgb(0xffd400),
            dim: rgb(0xa79bd8),
            highlight: rgb(0xff2e93),
            highlight_text: rgb(0xffffff),
            inactive_highlight: rgb(0x4b3a8f),
            error: rgb(0xff5e5b),
            message: rgb(0x00e5ff),
            tagged: rgb(0xff9f1c),
            executable: rgb(0x7cff6b),
            symlink: rgb(0x00e5ff),
            special: rgb(0xc77dff),
            bar_low: rgb(0x7cff6b),
            bar_mid: rgb(0xffd400),
            bar_high: rgb(0xff5e5b),
            archive: rgb(0xff9f1c),
            image: rgb(0xff2e93),
            media: rgb(0xc77dff),
            document: rgb(0xd9d2ff),
            code: rgb(0x4dd0e1),
            data: rgb(0x9be7ff),
            rounded: true,
            type_colors: true,
        }
    }

    /// Many colors at once, warm ones on a deep teal: coral borders, a
    /// sun-yellow key, a hibiscus selection, and each kind of file in its
    /// own color.
    pub fn tropical() -> Self {
        Theme {
            background: rgb(0x0f2a2e),
            text: rgb(0xfff7e6),
            border: rgb(0xff7a59),
            active_border: rgb(0xffd23f),
            key: rgb(0xffd23f),
            dim: rgb(0x8fb8b0),
            highlight: rgb(0xc2185b),
            highlight_text: rgb(0xffffff),
            inactive_highlight: rgb(0x1f4f52),
            error: rgb(0xff5c5c),
            message: rgb(0x3ddc97),
            tagged: rgb(0xffb627),
            executable: rgb(0x7bd389),
            symlink: rgb(0x4cc9f0),
            special: rgb(0xc77dff),
            bar_low: rgb(0x3ddc97),
            bar_mid: rgb(0xffd23f),
            bar_high: rgb(0xff5c5c),
            archive: rgb(0xff9f43),
            image: rgb(0xff6fb5),
            media: rgb(0xb388ff),
            document: rgb(0xfff1d0),
            code: rgb(0x4cc9f0),
            data: rgb(0x2ec4b6),
            rounded: true,
            type_colors: true,
        }
    }

    /// Shades of green, from the background of a dense forest to the lime
    /// of new leaves; amber for the tags, so they stand out.
    pub fn forest() -> Self {
        Theme {
            background: rgb(0x0e1f16),
            text: rgb(0xe3f2e1),
            border: rgb(0x2f5d43),
            active_border: rgb(0x7bd88f),
            key: rgb(0xc5e478),
            dim: rgb(0x7fa88b),
            highlight: rgb(0x24734a),
            highlight_text: rgb(0xf4fff4),
            inactive_highlight: rgb(0x1d3a2a),
            error: rgb(0xff6b6b),
            message: rgb(0xa8e6a3),
            tagged: rgb(0xf2c14e),
            executable: rgb(0x9be564),
            symlink: rgb(0x5fd3b5),
            special: rgb(0x7fd1c7),
            bar_low: rgb(0x7bd88f),
            bar_mid: rgb(0xf2c14e),
            bar_high: rgb(0xff6b6b),
            archive: rgb(0xe9c46a),
            image: rgb(0xb5e48c),
            media: rgb(0x76c893),
            document: rgb(0xd8f3dc),
            code: rgb(0x52b69a),
            data: rgb(0x99d98c),
            rounded: true,
            type_colors: true,
        }
    }

    /// Shades of blue going from midnight to azure and aqua: none of them
    /// the blue of XTree, and gold for the tags.
    pub fn ocean() -> Self {
        Theme {
            background: rgb(0x0b1426),
            text: rgb(0xe6f1ff),
            border: rgb(0x2c4a73),
            active_border: rgb(0x4cc9f0),
            key: rgb(0x90e0ef),
            dim: rgb(0x6f8fbf),
            highlight: rgb(0x2f5bd3),
            highlight_text: rgb(0xffffff),
            inactive_highlight: rgb(0x17294a),
            error: rgb(0xff6b81),
            message: rgb(0x48cae4),
            tagged: rgb(0xffd166),
            executable: rgb(0x64dfdf),
            symlink: rgb(0x80ffdb),
            special: rgb(0xb8c0ff),
            bar_low: rgb(0x48cae4),
            bar_mid: rgb(0xffd166),
            bar_high: rgb(0xff6b81),
            archive: rgb(0xf4a261),
            image: rgb(0xa0c4ff),
            media: rgb(0xbdb2ff),
            document: rgb(0xdbe9ff),
            code: rgb(0x00b4d8),
            data: rgb(0x90e0ef),
            rounded: true,
            type_colors: true,
        }
    }

    pub fn by_name(name: &str) -> Option<Self> {
        THEMES.iter().find(|(n, _)| *n == name).map(|(_, f)| f())
    }

    pub fn from_config(config: &Config) -> Result<Self, String> {
        let mut theme = Self::by_name(&config.theme).ok_or_else(|| {
            let names: Vec<&str> = THEMES.iter().map(|(n, _)| *n).collect();
            format!("unknown theme '{}' ({})", config.theme, names.join(", "))
        })?;
        let mut names: Vec<_> = config.colors.iter().collect();
        names.sort();
        for (name, value) in names {
            let color = Color::from_str(value)
                .map_err(|_| format!("invalid color '{value}' for {name}"))?;
            let slot = match name.as_str() {
                "background" => &mut theme.background,
                "text" => &mut theme.text,
                "border" => &mut theme.border,
                "active_border" => &mut theme.active_border,
                "key" => &mut theme.key,
                "dim" => &mut theme.dim,
                "highlight" => &mut theme.highlight,
                "highlight_text" => &mut theme.highlight_text,
                "inactive_highlight" => &mut theme.inactive_highlight,
                "error" => &mut theme.error,
                "message" => &mut theme.message,
                "tagged" => &mut theme.tagged,
                "executable" => &mut theme.executable,
                "symlink" => &mut theme.symlink,
                "special" => &mut theme.special,
                "bar_low" => &mut theme.bar_low,
                "bar_mid" => &mut theme.bar_mid,
                "bar_high" => &mut theme.bar_high,
                "archive" => &mut theme.archive,
                "image" => &mut theme.image,
                "media" => &mut theme.media,
                "document" => &mut theme.document,
                "code" => &mut theme.code,
                "data" => &mut theme.data,
                other => return Err(format!("unknown color name '{other}'")),
            };
            *slot = color;
        }
        theme.type_colors = config.options.type_colors;
        match config.options.borders {
            Borders::Theme => {}
            Borders::Plain => theme.rounded = false,
            Borders::Rounded => theme.rounded = true,
        }
        Ok(theme)
    }

    /// Generates a Vim/Neovim script (`-S`) that applies this theme's palette.
    /// When `in_frame` is true, normal background cells stay `NONE` (`Reset`)
    /// so `term::apply_theme` paints them with Xylem's exact background color.
    pub fn vim_script(&self, in_frame: bool) -> String {
        let is_rgb =
            matches!(self.background, Color::Rgb(..)) || matches!(self.text, Color::Rgb(..));
        let mut out = String::from(
            "\" Generated by Xylem to match the active theme.\n\
             if !exists(\"g:syntax_on\")\n\
               silent! syntax enable\n\
             endif\n",
        );
        if is_rgb {
            out.push_str(
                "if !has('nvim')\n\
                   silent! let &t_8f = \"\\<Esc>[38;2;%lu;%lu;%lum\"\n\
                   silent! let &t_8b = \"\\<Esc>[48;2;%lu;%lu;%lum\"\n\
                 endif\n\
                 silent! set termguicolors\n",
            );
        } else {
            out.push_str("silent! set notermguicolors\n");
        }
        let bg = if in_frame {
            Color::Reset
        } else {
            self.background
        };
        let normal_fg = if in_frame { Color::Reset } else { self.text };
        let hi = |out: &mut String, groups: &[&str], fg: Color, bg: Color, bold: bool| {
            let (cfg, gfg) = vim_color(fg);
            let (cbg, gbg) = vim_color(bg);
            let attr = if bold { "bold" } else { "NONE" };
            for g in groups {
                out.push_str(&format!(
                    "silent! hi {g} ctermfg={cfg} ctermbg={cbg} guifg={gfg} guibg={gbg} cterm={attr} gui={attr}\n"
                ));
            }
        };
        hi(
            &mut out,
            &["Normal", "NormalNC", "SignColumn", "FoldColumn"],
            normal_fg,
            bg,
            false,
        );
        hi(
            &mut out,
            &["EndOfBuffer", "NonText", "SpecialKey", "LineNr", "Comment"],
            self.dim,
            bg,
            false,
        );
        hi(
            &mut out,
            &[
                "CursorLineNr",
                "Statement",
                "Keyword",
                "Conditional",
                "Repeat",
                "Label",
                "Operator",
                "Title",
                "Question",
                "MoreMsg",
                "ModeMsg",
            ],
            self.key,
            bg,
            true,
        );
        hi(
            &mut out,
            &[
                "Type",
                "StorageClass",
                "Structure",
                "Typedef",
                "Identifier",
                "Function",
            ],
            self.symlink,
            bg,
            false,
        );
        hi(
            &mut out,
            &[
                "String",
                "Character",
                "Number",
                "Boolean",
                "Float",
                "Constant",
                "PreProc",
                "Include",
                "Define",
                "Macro",
            ],
            self.executable,
            bg,
            false,
        );
        hi(&mut out, &["Special", "Directory"], self.special, bg, false);
        hi(
            &mut out,
            &[
                "Visual",
                "Search",
                "IncSearch",
                "CurSearch",
                "PmenuSel",
                "WildMenu",
            ],
            self.highlight_text,
            self.highlight,
            false,
        );
        hi(
            &mut out,
            &["StatusLine"],
            self.highlight_text,
            self.highlight,
            true,
        );
        hi(
            &mut out,
            &["StatusLineNC", "Pmenu", "Folded"],
            self.text,
            self.inactive_highlight,
            false,
        );
        hi(
            &mut out,
            &["VertSplit", "WinSeparator"],
            self.border,
            bg,
            false,
        );
        hi(
            &mut out,
            &["ErrorMsg", "Error", "Todo", "WarningMsg"],
            self.error,
            bg,
            true,
        );
        out
    }
}

fn vim_color(c: Color) -> (String, String) {
    match c {
        Color::Reset => ("NONE".into(), "NONE".into()),
        Color::Black => ("0".into(), "#000000".into()),
        Color::Red => ("1".into(), "#aa0000".into()),
        Color::Green => ("2".into(), "#00aa00".into()),
        Color::Yellow => ("3".into(), "#aa5500".into()),
        Color::Blue => ("4".into(), "#0000aa".into()),
        Color::Magenta => ("5".into(), "#aa00aa".into()),
        Color::Cyan => ("6".into(), "#00aaaa".into()),
        Color::Gray => ("7".into(), "#aaaaaa".into()),
        Color::DarkGray => ("8".into(), "#555555".into()),
        Color::LightRed => ("9".into(), "#ff5555".into()),
        Color::LightGreen => ("10".into(), "#55ff55".into()),
        Color::LightYellow => ("11".into(), "#ffff55".into()),
        Color::LightBlue => ("12".into(), "#5555ff".into()),
        Color::LightMagenta => ("13".into(), "#ff55ff".into()),
        Color::LightCyan => ("14".into(), "#55ffff".into()),
        Color::White => ("15".into(), "#ffffff".into()),
        Color::Indexed(i) => (i.to_string(), "NONE".into()),
        Color::Rgb(r, g, b) => ("NONE".into(), format!("#{r:02x}{g:02x}{b:02x}")),
    }
}

/// How dates and numbers appear on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Formats {
    pub date: DateFormat,
    pub number: NumberFormat,
}

// Theme and formats can change while running (configuration screen), and are
// read on every redraw: they live in simple globals.
static THEME: RwLock<Option<Theme>> = RwLock::new(None);
static FORMATS: RwLock<Formats> = RwLock::new(Formats {
    date: DateFormat::Iso,
    number: NumberFormat::Comma,
});

pub fn set_theme(theme: Theme) {
    *THEME.write().unwrap_or_else(|e| e.into_inner()) = Some(theme);
}

/// The theme in use (the classic one, if none was set).
pub fn theme() -> Theme {
    THEME
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .unwrap_or_else(Theme::classic)
}

pub fn set_formats(formats: Formats) {
    *FORMATS.write().unwrap_or_else(|e| e.into_inner()) = formats;
}

pub fn formats() -> Formats {
    *FORMATS.read().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_text_means_defaults() {
        assert_eq!(Config::parse(DEFAULT_CONFIG).unwrap(), Config::default());
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }

    #[test]
    fn themes_and_color_overrides() {
        let c = Config::parse(
            "theme = \"dark\"\n[options]\nconfirm_quit = false\n[colors]\nkey = \"#ff8800\"\nborder = \"240\"",
        )
        .unwrap();
        assert!(!c.options.confirm_quit);
        let t = Theme::from_config(&c).unwrap();
        assert_eq!(t.key, Color::Rgb(0xff, 0x88, 0x00));
        assert_eq!(t.border, Color::Indexed(240));
        assert_eq!(t.background, Theme::dark().background);
        for (name, _) in THEMES {
            assert!(Theme::by_name(name).is_some());
        }
        assert_eq!(Theme::nord().background, Color::Rgb(0x2e, 0x34, 0x40));
        assert_eq!(
            Theme::by_name("graphite"),
            Some(Theme::graphite()),
            "new themes are in THEMES"
        );
    }

    /// The relative luminance of WCAG 2, for the contrast test below.
    fn luminance(c: Color) -> f64 {
        let Color::Rgb(r, g, b) = c else {
            panic!("not an RGB color: {c:?}");
        };
        let lin = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.039_28 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
    }

    fn contrast(a: Color, b: Color) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn the_newer_themes_keep_text_readable() {
        // WCAG AA asks 4.5:1 for normal text.
        for (name, theme) in [
            ("tropical", Theme::tropical()),
            ("forest", Theme::forest()),
            ("ocean", Theme::ocean()),
        ] {
            assert_eq!(Theme::by_name(name), Some(theme), "{name} is in THEMES");
            let pairs = [
                ("text", theme.text, theme.background),
                ("dim", theme.dim, theme.background),
                ("key", theme.key, theme.background),
                ("tagged", theme.tagged, theme.background),
                ("error", theme.error, theme.background),
                ("selection", theme.highlight_text, theme.highlight),
                ("other window", theme.text, theme.inactive_highlight),
            ];
            for (what, fg, bg) in pairs {
                let ratio = contrast(fg, bg);
                assert!(ratio >= 4.5, "{name}: {what} has {ratio:.1}:1");
            }
        }
    }

    #[test]
    fn decimals_follow_the_thousands_separator() {
        assert_eq!(NumberFormat::Comma.decimal(), '.');
        assert_eq!(NumberFormat::Dot.decimal(), ',');
        assert_eq!(NumberFormat::Space.decimal(), ',');
        assert_eq!(NumberFormat::Plain.decimal(), '.');
        assert_eq!(one_decimal_with(292.24, ','), "292,2");
        assert_eq!(one_decimal_with(5.75, '.'), "5.8");
        assert_eq!(group_digits(34_918_255_800, Some('.')), "34.918.255.800");
        assert_eq!(group_digits(1234, None), "1234");
    }

    #[test]
    fn parses_option_values() {
        let c = Config::parse(
            "[options]\nsort = \"size\"\nsort_descending = true\ndate_format = \"dd/mm/yyyy\"\nnumber_format = \"1.234\"",
        )
        .unwrap();
        assert_eq!(c.options.initial_sort().label(), "Size↓");
        assert_eq!(c.options.date_format, DateFormat::Dmy);
        assert_eq!(c.options.number_format.separator(), Some('.'));
        assert!(Config::parse("[options]\nsort = \"color\"").is_err());
        assert!(Config::parse("[options]\ndate_format = \"yy\"").is_err());
        let c = Config::parse("[options]\nclock_seconds = true").unwrap();
        assert!(c.options.clock_seconds);
        assert!(!Config::parse("").unwrap().options.clock_seconds);
        assert!(
            Config::parse("[options]\nmouse = true")
                .unwrap()
                .options
                .mouse
        );
        assert!(!Config::parse("").unwrap().options.mouse);
    }

    #[test]
    fn reader_pictures_is_on_unless_the_file_says_false() {
        assert!(Config::parse("").unwrap().options.reader_pictures);
        let c = Config::parse("[options]\nreader_pictures = false").unwrap();
        assert!(!c.options.reader_pictures);
    }

    #[test]
    fn pictures_are_auto_unless_the_file_says_blocks() {
        assert_eq!(Config::parse("").unwrap().options.pictures, Pictures::Auto);
        let c = Config::parse("[options]\npictures = \"blocks\"").unwrap();
        assert_eq!(c.options.pictures, Pictures::Blocks);
        // A way named in the file, for a terminal that has it and does not
        // say so.
        for (name, way) in [
            ("kitty", Pictures::Kitty),
            ("iterm2", Pictures::Iterm2),
            ("sixel", Pictures::Sixel),
        ] {
            let c = Config::parse(&format!("[options]\npictures = \"{name}\"")).unwrap();
            assert_eq!(c.options.pictures, way);
            assert_eq!(way.as_str(), name);
            // F12 goes between the two; from a way named, to half blocks.
            assert_eq!(way.next(), Pictures::Blocks);
        }
        assert!(Config::parse("[options]\npictures = \"octants\"").is_err());
        assert_eq!(Pictures::Auto.next(), Pictures::Blocks);
        assert_eq!(Pictures::Blocks.next(), Pictures::Auto);
    }

    #[test]
    fn blocks_are_half_unless_the_file_says_finer() {
        assert_eq!(Config::parse("").unwrap().options.blocks, Blocks::Half);
        for (name, blocks) in [
            ("half", Blocks::Half),
            ("sextants", Blocks::Sextants),
            ("octants", Blocks::Octants),
        ] {
            let c = Config::parse(&format!("[options]\nblocks = \"{name}\"")).unwrap();
            assert_eq!(c.options.blocks, blocks);
            assert_eq!(blocks.as_str(), name);
        }
        assert!(Config::parse("[options]\nblocks = \"braille\"").is_err());
    }

    #[test]
    fn choices_cycle() {
        assert_eq!(DateFormat::Mdy.next(), DateFormat::Iso);
        assert_eq!(NumberFormat::Comma.next(), NumberFormat::Dot);
        assert_eq!(SortKey::Size.next(), SortKey::Name);
        assert_eq!(PruneConfirm::Y.next().as_str(), "prune");
    }

    #[test]
    fn auto_is_a_32nd_of_ram_between_16_and_256_mib() {
        const MIB: u64 = 1 << 20;
        const GIB: u64 = 1 << 30;
        assert_eq!(ViewerMaxSize::Auto.bytes(Some(8 * GIB)), 256 * MIB);
        assert_eq!(ViewerMaxSize::Auto.bytes(Some(6 * GIB)), 192 * MIB);
        assert_eq!(ViewerMaxSize::Auto.bytes(Some(512 * MIB)), 16 * MIB);
        assert_eq!(ViewerMaxSize::Auto.bytes(Some(64 * GIB)), 256 * MIB);
        assert_eq!(ViewerMaxSize::Auto.bytes(None), 16 * MIB);
        assert_eq!(ViewerMaxSize::Mib1024.bytes(Some(512 * MIB)), 1024 * MIB);
    }

    #[test]
    fn viewer_max_size_is_read() {
        assert_eq!(Options::default().viewer_max_size, ViewerMaxSize::Auto);
        let c = Config::parse("[options]\nviewer_max_size = \"64\"").unwrap();
        assert_eq!(c.options.viewer_max_size, ViewerMaxSize::Mib64);
        assert!(Config::parse("[options]\nviewer_max_size = \"65\"").is_err());
    }

    #[test]
    fn icons_is_read() {
        assert_eq!(Options::default().icons, IconStyle::None);
        let c = Config::parse("[options]\nicons = \"nerd-fonts\"").unwrap();
        assert_eq!(c.options.icons, IconStyle::NerdFonts);
        assert_eq!(IconStyle::None.next(), IconStyle::NerdFonts);
        assert_eq!(IconStyle::NerdFonts.next(), IconStyle::None);
        assert!(Config::parse("[options]\nicons = \"emoji\"").is_err());
    }

    #[test]
    fn legacy_charset_is_read() {
        assert_eq!(Options::default().legacy_charset, LegacyCharset::Auto);
        let c = Config::parse("[options]\nlegacy_charset = \"cp850\"").unwrap();
        assert_eq!(c.options.legacy_charset, LegacyCharset::Cp850);
        assert_eq!(
            c.options.legacy_charset.fallback(),
            Some(crate::charset::Charset::Cp850)
        );
        assert_eq!(LegacyCharset::Auto.fallback(), None);
        assert!(Config::parse("[options]\nlegacy_charset = \"latin1\"").is_err());
    }

    #[test]
    fn reports_mistakes() {
        assert!(
            Config::parse("theme = \"pink\"")
                .unwrap_err()
                .contains("unknown theme")
        );
        assert!(
            Config::parse("[colors]\nkey = \"nope\"")
                .unwrap_err()
                .contains("invalid color")
        );
        assert!(
            Config::parse("[colors]\nkeys = \"red\"")
                .unwrap_err()
                .contains("unknown color")
        );
        assert!(Config::parse("tema = \"dark\"").is_err(), "unknown field");
        assert!(Config::parse("theme = ").is_err(), "syntax");
        let bad_key = Config::parse("[keys.any]\n\"f3\" = \"explode\"").unwrap_err();
        assert!(bad_key.contains("unknown command"), "{bad_key}");
    }

    #[test]
    fn the_sandbox_is_read_under_its_name_of_before_and_saved_under_the_new() {
        assert!(Options::default().sandbox);
        let old = Config::parse("[options]\npdf_sandbox = false").unwrap();
        assert!(!old.options.sandbox);
        let new = Config::parse("[options]\nsandbox = false").unwrap();
        assert!(!new.options.sandbox);

        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("config.toml");
        std::fs::write(
            &path,
            "[options]\neditor = \"vim\"\n# why it is off\npdf_sandbox = false\nscan_max_files = 5\n",
        )
        .unwrap();
        let (config, err) = Config::load_from(&path);
        assert!(err.is_none(), "{err:?}");
        config.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# why it is off\nsandbox = false"), "{text}");
        assert!(!text.contains("pdf_sandbox"), "{text}");
        let (again, err) = Config::load_from(&path);
        assert!(err.is_none(), "{err:?}");
        assert!(!again.options.sandbox);
    }

    #[test]
    fn save_keeps_comments_and_other_sections() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("xylem/config.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "# meu comentário\ntheme = \"dark\"\n\n[options]\n# sobre o editor\neditor = \"vim\"\n\n[colors]\nkey = \"red\"\n",
        )
        .unwrap();

        let (mut config, err) = Config::load_from(&path);
        assert!(err.is_none());
        config.theme = "nord".into();
        config.options.editor = "nano".into();
        config.options.show_hidden = false;
        config.save(&path).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# meu comentário"));
        assert!(
            text.contains("# sobre o editor\neditor = \"nano\""),
            "{text}"
        );
        assert!(text.contains("key = \"red\""));
        let (reloaded, err) = Config::load_from(&path);
        assert!(err.is_none(), "{err:?}");
        assert_eq!(reloaded.theme, "nord");
        assert!(!reloaded.options.show_hidden);
        assert_eq!(reloaded.colors["key"], "red");
    }

    #[test]
    fn save_without_file_starts_from_the_example() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("new/config.toml");
        let config = Config {
            theme: "gruvbox".into(),
            ..Config::default()
        };
        config.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# Xylem configuration"));
        assert_eq!(Config::load_from(&path).0, config);
    }

    #[test]
    fn config_path_ends_in_xt_dir() {
        // Only reads the variable; doesn't touch the environment of the other tests.
        let path = Config::path().unwrap();
        assert!(path.ends_with("xylem/config.toml"));
    }

    #[test]
    fn vim_script_matches_theme_and_frame_mode() {
        let classic = Theme::by_name("classic").unwrap();
        let framed = classic.vim_script(true);
        assert!(framed.contains("hi Normal ctermfg=NONE ctermbg=NONE"));
        assert!(framed.contains("hi LineNr ctermfg=12 ctermbg=NONE"));
        assert!(!framed.contains("set termguicolors"));

        let standalone = classic.vim_script(false);
        assert!(standalone.contains("hi Normal ctermfg=15 ctermbg=4"));

        let nord = Theme::by_name("nord").unwrap();
        let rgb_framed = nord.vim_script(true);
        assert!(rgb_framed.contains("set termguicolors"));
        assert!(rgb_framed.contains("guibg=NONE"));
    }
}
