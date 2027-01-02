//! Settings screen (F12 or Alt+F10), in the style of ZTreeWin's:
//! pages of options, the option's letter changes the value, F3 saves, Esc
//! cancels and F4 picks the theme (with an instant preview).

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::config::{self, Choice, Config, CopyPaths, THEMES, TerminalTheme, Theme};
use crate::git;
use crate::input::{LineEvent, LineInput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opt {
    Editor,
    EditorInFrame,
    EditorTheme,
    EditBinary,
    BinaryEditor,
    HelpLanguage,
    Opener,
    DateFormat,
    NumberFormat,
    ShowHidden,
    FileDisplay,
    SyntaxColors,
    ViewerWrap,
    ViewerLineNumbers,
    ViewerDecompress,
    LegacyCharset,
    ViewerMaxSize,
    Icons,
    TypeColors,
    Borders,
    Splash,
    ClockSeconds,
    Mouse,
    Pictures,
    #[cfg_attr(not(feature = "update-check"), allow(dead_code))]
    CheckUpdates,
    Sort,
    SortDescending,
    EnterViews,
    ConfirmQuit,
    DeleteToTrash,
    FuzzyTagAll,
    ReaderWidth,
    ReaderParagraphs,
    ReaderJustify,
    ReadingWpm,
    ReadingStats,
    ReadingIdle,
    ReadingTitles,
    ReaderPictures,
    RarReader,
    ReaderSpread,
    ComicPageFirst,
    PruneConfirmation,
    HistorySkipAt,
    CompareIgnore2s,
    CompareIgnore1h,
    AutoRefresh,
    Git,
    GitTrusted,
    IndexIgnore,
    CopyPaths,
    TerminalTheme,
    TerminalHistory,
}

type Page = (&'static str, &'static [(char, &'static str, Opt)]);

#[cfg(unix)]
const EDITOR_LABEL: &str = "Editor (empty: $VISUAL, $EDITOR, vi)";
#[cfg(all(unix, not(target_os = "macos")))]
const OPENER_LABEL: &str = "Open with (empty: xdg-open)";
#[cfg(target_os = "macos")]
const OPENER_LABEL: &str = "Open with (empty: open)";
#[cfg(unix)]
const BINARY_EDITOR_LABEL: &str = "Binary editor (empty: auto — hexedit, heh, bvi, dhex)";
#[cfg(windows)]
const EDITOR_LABEL: &str = "Editor (empty: %VISUAL%, %EDITOR%, notepad)";
#[cfg(windows)]
const OPENER_LABEL: &str = "Open with (empty: start)";
#[cfg(windows)]
const BINARY_EDITOR_LABEL: &str = "Binary editor (empty: auto — heh, hexedit, bvi)";

const CONFIRMATIONS_COMMON: [(char, &str, Opt); 6] = [
    ('A', "Quit confirmation", Opt::ConfirmQuit),
    ('B', "Delete to trash / Recycle Bin", Opt::DeleteToTrash),
    ('C', "Prune confirmation (type)", Opt::PruneConfirmation),
    (
        'D',
        "Entries starting with @ are not saved in history",
        Opt::HistorySkipAt,
    ),
    (
        'E',
        "Built-in terminal keeps a shell history of its own",
        Opt::TerminalHistory,
    ),
    (
        'F',
        "Alt+T in the fuzzy find tags every match, not only the 500 shown",
        Opt::FuzzyTagAll,
    ),
];

/// With the `update-check` feature, the option to look for new versions.
#[cfg(feature = "update-check")]
const CONFIRMATIONS: &[(char, &str, Opt)] = &{
    let c = CONFIRMATIONS_COMMON;
    [
        c[0],
        c[1],
        c[2],
        c[3],
        c[4],
        c[5],
        (
            'G',
            "Look for a new version once a day (only its number is fetched)",
            Opt::CheckUpdates,
        ),
    ]
};
#[cfg(not(feature = "update-check"))]
const CONFIRMATIONS: &[(char, &str, Opt)] = &CONFIRMATIONS_COMMON;

pub const PAGES: &[Page] = &[
    (
        "Programs and formats",
        &[
            ('A', EDITOR_LABEL, Opt::Editor),
            ('B', OPENER_LABEL, Opt::Opener),
            ('C', "Date format", Opt::DateFormat),
            ('D', "Number format", Opt::NumberFormat),
            (
                'E',
                "Git commands (Ctrl+G) and status in the file list",
                Opt::Git,
            ),
            (
                'F',
                "Open the editor (E) inside Xylem's frame",
                Opt::EditorInFrame,
            ),
            (
                'G',
                "Editor uses Xylem's color theme (vi/vim/nvim and frame)",
                Opt::EditorTheme,
            ),
            (
                'H',
                "Help language (F1, L switches while open)",
                Opt::HelpLanguage,
            ),
            ('I', "Edit binary files with E", Opt::EditBinary),
            ('J', BINARY_EDITOR_LABEL, Opt::BinaryEditor),
            (
                'K',
                "Trusted Git folders, separated by ; (empty: none)",
                Opt::GitTrusted,
            ),
        ],
    ),
    (
        "Display and sorting",
        &[
            ('A', "Show hidden files and directories", Opt::ShowHidden),
            ('B', "Initial sort", Opt::Sort),
            ('C', "Initial sort order", Opt::SortDescending),
            ('D', "Enter in the file window", Opt::EnterViews),
            ('E', "Initial file display (Alt+F)", Opt::FileDisplay),
            ('F', "Syntax colors in the viewer", Opt::SyntaxColors),
            ('G', "Soft wrap in the viewer (W)", Opt::ViewerWrap),
            (
                'H',
                "Line numbers in the text viewer (#)",
                Opt::ViewerLineNumbers,
            ),
            ('I', "Built-in terminal colors (Alt+X)", Opt::TerminalTheme),
            (
                'J',
                "Show .gz/.xz/.zst/.bz2 decompressed in the viewer",
                Opt::ViewerDecompress,
            ),
            (
                'K',
                "Charset of non-UTF-8 files (O in the viewer)",
                Opt::LegacyCharset,
            ),
            (
                'L',
                "Largest part of a file the viewer reads",
                Opt::ViewerMaxSize,
            ),
            ('M', "Icons and glyphs (Nerd Fonts)", Opt::Icons),
            ('N', "Color file names by type", Opt::TypeColors),
            ('O', "Window borders", Opt::Borders),
            ('P', "Start screen with the name", Opt::Splash),
            ('Q', "Clock with seconds", Opt::ClockSeconds),
            (
                'R',
                "Mouse (clicks, wheel, right-click menu; Shift+drag selects text)",
                Opt::Mouse,
            ),
            ('S', "Pictures in the viewer", Opt::Pictures),
        ],
    ),
    ("Confirmations and history", CONFIRMATIONS),
    (
        "Copy, compare and refresh",
        &[
            (
                'A',
                "Compare ignores 2 second timestamp difference",
                Opt::CompareIgnore2s,
            ),
            (
                'B',
                "Compare ignores 1 hour difference (daylight saving)",
                Opt::CompareIgnore1h,
            ),
            ('C', "Automatically refresh directories", Opt::AutoRefresh),
            (
                'D',
                "Alt+C / Alt+M recreate paths from (F7 at the prompt)",
                Opt::CopyPaths,
            ),
            (
                'E',
                "Folders and files the index leaves out, separated by ;",
                Opt::IndexIgnore,
            ),
        ],
    ),
    (
        "Reading (ebooks)",
        &[
            ('A', "Width of the text column", Opt::ReaderWidth),
            ('B', "Paragraphs", Opt::ReaderParagraphs),
            ('C', "Justify the text", Opt::ReaderJustify),
            ('D', "Reading speed, for the time left", Opt::ReadingWpm),
            (
                'E',
                "Keep the time spent reading (books remembered with R)",
                Opt::ReadingStats,
            ),
            (
                'F',
                "Minutes without a key before the clock stops",
                Opt::ReadingIdle,
            ),
            (
                'G',
                "Keep the titles of the books, for a list of them",
                Opt::ReadingTitles,
            ),
            (
                'H',
                "Pictures inside the lines and between the paragraphs",
                Opt::ReaderPictures,
            ),
            (
                'I',
                "Program that reads comics in RAR, as 7-Zip (empty: none)",
                Opt::RarReader,
            ),
            (
                'J',
                "Two pages side by side in comics, on a wide screen",
                Opt::ReaderSpread,
            ),
            (
                'K',
                "Comics: ] and [ show a new page whole before its panels",
                Opt::ComicPageFirst,
            ),
        ],
    ),
];

/// The widths of the text column F12 goes through (0: the whole window).
const READER_WIDTHS: &[u16] = &[0, 60, 66, 70, 80, 100];
/// The reading speeds F12 goes through, in words per minute.
const READING_SPEEDS: &[u16] = &[150, 200, 250, 300, 350, 400, 500];
/// The minutes without a key before the reading clock stops, in F12.
const READING_IDLES: &[u16] = &[1, 2, 3, 5, 10];

/// The value after `current` in `values`, round; one not there goes to the
/// first.
fn next_of(values: &[u16], current: u16) -> u16 {
    match values.iter().position(|&v| v == current) {
        Some(i) => values[(i + 1) % values.len()],
        None => values[0],
    }
}

fn yes_no(b: bool) -> String {
    if b { "Yes" } else { "No" }.into()
}

impl Opt {
    pub fn value(self, c: &Config) -> String {
        let o = &c.options;
        match self {
            Opt::Editor if o.editor.is_empty() => "(default)".into(),
            Opt::Editor => o.editor.clone(),
            Opt::EditorInFrame => yes_no(o.editor_in_frame),
            Opt::EditorTheme => yes_no(o.editor_theme),
            Opt::EditBinary => yes_no(o.edit_binary),
            Opt::BinaryEditor => {
                if !o.binary_editor.trim().is_empty() {
                    o.binary_editor.clone()
                } else if let Some((_, cmd)) = c
                    .editors
                    .0
                    .iter()
                    .find(|(k, v)| k == crate::editors::BINARY && !v.trim().is_empty())
                {
                    format!("(from [editors]: {})", cmd.trim())
                } else if let Some(found) = crate::shell::detect_binary_editor() {
                    format!("(auto: {found})")
                } else {
                    "(auto: none found)".into()
                }
            }
            Opt::HelpLanguage => {
                let raw = o.help_language.trim();
                if raw.is_empty() || raw.eq_ignore_ascii_case("auto") {
                    let det = crate::help::detect_system_language();
                    format!("Auto ({det} · {})", crate::help::language_label(&det))
                } else {
                    let code = crate::help::normalize_lang(raw);
                    format!("{code} ({})", crate::help::language_label(&code))
                }
            }
            Opt::Opener if o.opener.is_empty() => "(default)".into(),
            Opt::Opener => o.opener.clone(),
            Opt::DateFormat => o.date_format.as_str().into(),
            Opt::NumberFormat => o.number_format.as_str().into(),
            Opt::ShowHidden => yes_no(o.show_hidden),
            Opt::SyntaxColors => yes_no(o.syntax_highlight),
            Opt::ViewerWrap => yes_no(o.viewer_wrap),
            Opt::ViewerLineNumbers => yes_no(o.viewer_line_numbers),
            Opt::ViewerDecompress => yes_no(o.viewer_decompress),
            Opt::LegacyCharset => o.legacy_charset.as_str().into(),
            Opt::ViewerMaxSize => {
                let bytes = o
                    .viewer_max_size
                    .bytes(crate::platform::memory().map(|m| m.total));
                let size = format!("{} MiB", bytes >> 20);
                match o.viewer_max_size {
                    crate::config::ViewerMaxSize::Auto => format!("auto ({size})"),
                    _ => size,
                }
            }
            Opt::Icons => o.icons.as_str().into(),
            Opt::TypeColors => yes_no(o.type_colors),
            Opt::Borders => o.borders.as_str().into(),
            Opt::Splash => yes_no(o.splash),
            Opt::ClockSeconds => yes_no(o.clock_seconds),
            Opt::Mouse => yes_no(o.mouse),
            Opt::Pictures => match o.pictures {
                crate::config::Pictures::Auto => "The terminal's graphics, or half blocks".into(),
                crate::config::Pictures::Blocks => "Half blocks".into(),
                crate::config::Pictures::Kitty => "Kitty's protocol (set in the file)".into(),
                crate::config::Pictures::Iterm2 => "iTerm2's protocol (set in the file)".into(),
                crate::config::Pictures::Sixel => "Sixel (set in the file)".into(),
            },
            Opt::CheckUpdates => match o.check_updates {
                Some(check) => yes_no(check),
                None => "(not asked yet)".into(),
            },
            Opt::FileDisplay => match o.file_display.as_str() {
                "names" => "Names in columns".into(),
                "names_size" => "Names and sizes in columns".into(),
                "details" => "Details".into(),
                "owner" => "Owner and group".into(),
                "type" => "File type".into(),
                _ => "Long names".into(),
            },
            Opt::Sort => o.sort.as_str().into(),
            Opt::SortDescending => if o.sort_descending {
                "Descending"
            } else {
                "Ascending"
            }
            .into(),
            Opt::EnterViews => if o.enter_views {
                "View file"
            } else {
                "Back to tree"
            }
            .into(),
            Opt::ConfirmQuit => yes_no(o.confirm_quit),
            Opt::DeleteToTrash => yes_no(o.delete_to_trash),
            Opt::FuzzyTagAll => yes_no(o.fuzzy_tag_all),
            Opt::ReaderWidth if o.reader_width == 0 => "The whole window".into(),
            Opt::ReaderWidth => format!("{} columns", o.reader_width),
            Opt::ReaderParagraphs => match o.reader_paragraphs {
                crate::config::Paragraphs::Book => "Book: indented, touching".into(),
                crate::config::Paragraphs::Block => "Block: a blank row between".into(),
            },
            Opt::ReaderJustify => yes_no(o.reader_justify),
            Opt::ReaderPictures => yes_no(o.reader_pictures),
            Opt::ReaderSpread => yes_no(o.reader_spread),
            Opt::ComicPageFirst => yes_no(o.comic_page_first),
            Opt::RarReader if o.rar_reader.trim().is_empty() => {
                "(none: comics in RAR are not read)".into()
            }
            Opt::RarReader => o.rar_reader.clone(),
            Opt::ReadingWpm => format!("{} words per minute", o.reading_wpm),
            Opt::ReadingStats => yes_no(o.reading_stats),
            Opt::ReadingIdle | Opt::ReadingTitles if !o.reading_stats => "(needs E)".into(),
            Opt::ReadingIdle => format!("{} min", o.reading_idle),
            Opt::ReadingTitles => yes_no(o.reading_titles),
            Opt::PruneConfirmation => match o.prune_confirmation.as_str() {
                "prune" => "PRUNE".into(),
                "name" => "directory name".into(),
                _ => "Y".into(),
            },
            Opt::HistorySkipAt => yes_no(o.history_skip_at),
            Opt::TerminalHistory => yes_no(o.terminal_history),
            Opt::CompareIgnore2s => yes_no(o.compare_ignore_2s),
            Opt::CompareIgnore1h => yes_no(o.compare_ignore_1h),
            Opt::AutoRefresh => yes_no(o.auto_refresh),
            Opt::Git => yes_no(o.git),
            Opt::GitTrusted if o.git_trusted.is_empty() => "(none: all are hostile)".into(),
            Opt::GitTrusted => o.git_trusted.join("; "),
            Opt::IndexIgnore if o.index_ignore.is_empty() => "(none)".into(),
            Opt::IndexIgnore => o.index_ignore.join("; "),
            Opt::CopyPaths => match o.copy_paths {
                CopyPaths::Full => "Full (root of the disk)",
                CopyPaths::Tree => "Tree (root of Xylem's tree)",
                CopyPaths::Current => "Current (current directory, with its name)",
                CopyPaths::Relative => "Relative (below the current directory)",
            }
            .into(),
            Opt::TerminalTheme => match o.terminal_theme {
                TerminalTheme::Native => "Native (the terminal's own)",
                TerminalTheme::Xylem => "Xylem (background and text of the theme)",
                TerminalTheme::Solarized => "Solarized",
                TerminalTheme::Gruvbox => "Gruvbox",
                TerminalTheme::Nord => "Nord",
                TerminalTheme::Dracula => "Dracula",
                TerminalTheme::OneDark => "One Dark",
            }
            .into(),
        }
    }

    /// Moves to the next value. The Editor is text: returns `false` and the
    /// screen opens a field for typing.
    fn cycle(self, c: &mut Config) -> bool {
        let o = &mut c.options;
        match self {
            Opt::Editor
            | Opt::Opener
            | Opt::BinaryEditor
            | Opt::RarReader
            | Opt::GitTrusted
            | Opt::IndexIgnore => {
                return false;
            }
            Opt::EditorInFrame => o.editor_in_frame = !o.editor_in_frame,
            Opt::EditorTheme => o.editor_theme = !o.editor_theme,
            Opt::EditBinary => o.edit_binary = !o.edit_binary,
            Opt::HelpLanguage => {
                let mut choices = vec![String::from("auto")];
                choices.extend(crate::help::available_languages());
                let cur = if o.help_language.trim().is_empty()
                    || o.help_language.eq_ignore_ascii_case("auto")
                {
                    "auto".to_string()
                } else {
                    crate::help::normalize_lang(&o.help_language)
                };
                let next = match choices.iter().position(|c| c == &cur) {
                    Some(i) => (i + 1) % choices.len(),
                    None => 0,
                };
                o.help_language = choices[next].clone();
            }
            Opt::DateFormat => o.date_format = o.date_format.next(),
            Opt::NumberFormat => o.number_format = o.number_format.next(),
            Opt::ShowHidden => o.show_hidden = !o.show_hidden,
            Opt::SyntaxColors => o.syntax_highlight = !o.syntax_highlight,
            Opt::ViewerWrap => o.viewer_wrap = !o.viewer_wrap,
            Opt::ViewerLineNumbers => o.viewer_line_numbers = !o.viewer_line_numbers,
            Opt::ViewerDecompress => o.viewer_decompress = !o.viewer_decompress,
            Opt::LegacyCharset => o.legacy_charset = o.legacy_charset.next(),
            Opt::ViewerMaxSize => o.viewer_max_size = o.viewer_max_size.next(),
            Opt::Icons => o.icons = o.icons.next(),
            Opt::TypeColors => o.type_colors = !o.type_colors,
            Opt::Borders => o.borders = o.borders.next(),
            Opt::Splash => o.splash = !o.splash,
            Opt::ClockSeconds => o.clock_seconds = !o.clock_seconds,
            Opt::Mouse => o.mouse = !o.mouse,
            Opt::Pictures => o.pictures = o.pictures.next(),
            Opt::CheckUpdates => o.check_updates = Some(o.check_updates != Some(true)),
            Opt::FileDisplay => o.file_display = o.file_display.next(),
            Opt::Sort => o.sort = o.sort.next(),
            Opt::SortDescending => o.sort_descending = !o.sort_descending,
            Opt::EnterViews => o.enter_views = !o.enter_views,
            Opt::ConfirmQuit => o.confirm_quit = !o.confirm_quit,
            Opt::DeleteToTrash => o.delete_to_trash = !o.delete_to_trash,
            Opt::FuzzyTagAll => o.fuzzy_tag_all = !o.fuzzy_tag_all,
            Opt::ReaderWidth => o.reader_width = next_of(READER_WIDTHS, o.reader_width),
            Opt::ReaderParagraphs => o.reader_paragraphs = o.reader_paragraphs.next(),
            Opt::ReaderJustify => o.reader_justify = !o.reader_justify,
            Opt::ReaderPictures => o.reader_pictures = !o.reader_pictures,
            Opt::ReaderSpread => o.reader_spread = !o.reader_spread,
            Opt::ComicPageFirst => o.comic_page_first = !o.comic_page_first,
            Opt::ReadingWpm => o.reading_wpm = next_of(READING_SPEEDS, o.reading_wpm),
            Opt::ReadingStats => o.reading_stats = !o.reading_stats,
            Opt::ReadingIdle | Opt::ReadingTitles if !o.reading_stats => return false,
            Opt::ReadingIdle => o.reading_idle = next_of(READING_IDLES, o.reading_idle),
            Opt::ReadingTitles => o.reading_titles = !o.reading_titles,
            Opt::PruneConfirmation => o.prune_confirmation = o.prune_confirmation.next(),
            Opt::HistorySkipAt => o.history_skip_at = !o.history_skip_at,
            Opt::TerminalHistory => o.terminal_history = !o.terminal_history,
            Opt::CompareIgnore2s => o.compare_ignore_2s = !o.compare_ignore_2s,
            Opt::CompareIgnore1h => o.compare_ignore_1h = !o.compare_ignore_1h,
            Opt::AutoRefresh => o.auto_refresh = !o.auto_refresh,
            Opt::Git => o.git = !o.git,
            Opt::CopyPaths => o.copy_paths = o.copy_paths.next(),
            Opt::TerminalTheme => o.terminal_theme = o.terminal_theme.next(),
        }
        true
    }
}

/// What the screen asks of the App after a key.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Stay,
    Close,
    Save(Box<Config>),
}

/// Theme list for F4.
pub struct ThemePicker {
    pub index: usize,
}

pub struct Settings {
    /// Copy being edited.
    pub config: Config,
    original: Config,
    pub page: usize,
    pub selected: usize,
    /// Editing a text option (editor, Open program).
    pub editing: Option<(Opt, LineInput)>,
    pub picker: Option<ThemePicker>,
    /// Esc with changes: the next Esc discards them.
    pub confirm_discard: bool,
    /// Footer message (e.g. error while saving).
    pub message: Option<String>,
    /// The file had errors when Xylem opened it: saving would erase what the user
    /// wrote, so F3 stays blocked until they fix it.
    pub load_error: Option<String>,
}

impl Settings {
    pub fn new(config: Config, load_error: Option<String>) -> Self {
        Settings {
            original: config.clone(),
            config,
            page: 0,
            selected: 0,
            editing: None,
            picker: None,
            confirm_discard: false,
            message: load_error
                .as_ref()
                .map(|_| "Config file has errors: fix it before saving (F3 is disabled)".into()),
            load_error,
        }
    }

    pub fn dirty(&self) -> bool {
        self.config != self.original
    }

    pub fn items(&self) -> &'static [(char, &'static str, Opt)] {
        PAGES[self.page].1
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Outcome {
        if let Some((opt, input)) = &mut self.editing {
            match input.handle_key(key) {
                LineEvent::Submit => {
                    let text = input.text.trim().to_string();
                    match opt {
                        Opt::Opener => self.config.options.opener = text,
                        Opt::BinaryEditor => self.config.options.binary_editor = text,
                        Opt::RarReader => self.config.options.rar_reader = text,
                        Opt::GitTrusted => {
                            let folders: Vec<String> = text
                                .split(';')
                                .map(|folder| folder.trim().to_string())
                                .filter(|folder| !folder.is_empty())
                                .collect();
                            // Stays open: a folder that means nothing is a mistake.
                            if let Some(wrong) = git::invalid_trusted(&folders) {
                                self.message =
                                    Some(format!("{wrong}: use a full path or one under ~"));
                                return Outcome::Stay;
                            }
                            self.message = git::trusted_warning(&folders);
                            self.config.options.git_trusted = folders;
                        }
                        Opt::IndexIgnore => {
                            let patterns: Vec<String> = text
                                .split(';')
                                .map(|s| s.trim().to_string())
                                .filter(|s| !s.is_empty())
                                .collect();
                            if crate::index::has_removed_secrets(&patterns) {
                                self.message = Some("Secrets may be copied into the index".into());
                            }
                            self.config.options.index_ignore = patterns;
                        }
                        _ => self.config.options.editor = text,
                    }
                    self.editing = None;
                }
                LineEvent::Cancel => {
                    self.editing = None;
                    self.message = None;
                }
                LineEvent::Editing => {}
            }
            return Outcome::Stay;
        }
        if self.picker.is_some() {
            self.picker_key(key);
            return Outcome::Stay;
        }

        let discard_pending = std::mem::take(&mut self.confirm_discard);
        self.message = None;
        match key.code {
            KeyCode::Esc if self.dirty() && !discard_pending => {
                self.confirm_discard = true;
                self.message = Some("Unsaved changes: Esc again to discard, F3 to save".into());
            }
            KeyCode::Esc => {
                preview_theme(&self.original);
                return Outcome::Close;
            }
            KeyCode::F(3) => match &self.load_error {
                Some(e) => self.message = Some(format!("Cannot save: {e}")),
                None => return Outcome::Save(Box::new(self.config.clone())),
            },
            KeyCode::F(4) => {
                let index = THEMES
                    .iter()
                    .position(|(n, _)| *n == self.config.theme)
                    .unwrap_or(0);
                self.picker = Some(ThemePicker { index });
            }
            KeyCode::PageDown => self.go_to_page((self.page + 1).min(PAGES.len() - 1)),
            KeyCode::PageUp => self.go_to_page(self.page.saturating_sub(1)),
            KeyCode::Down => self.selected = (self.selected + 1).min(self.items().len() - 1),
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Enter | KeyCode::Char(' ') => self.change(self.selected),
            KeyCode::Char(c @ '1'..='9') => {
                let page = c as usize - '1' as usize;
                if page < PAGES.len() {
                    self.go_to_page(page);
                }
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                let letter = c.to_ascii_uppercase();
                if let Some(i) = self.items().iter().position(|(l, ..)| *l == letter) {
                    self.selected = i;
                    self.change(i);
                }
            }
            _ => {}
        }
        Outcome::Stay
    }

    fn go_to_page(&mut self, page: usize) {
        self.page = page;
        self.selected = 0;
    }

    fn change(&mut self, i: usize) {
        let opt = self.items()[i].2;
        if !opt.cycle(&mut self.config) {
            let current = match opt {
                Opt::Opener => self.config.options.opener.clone(),
                Opt::BinaryEditor => self.config.options.binary_editor.clone(),
                Opt::RarReader => self.config.options.rar_reader.clone(),
                Opt::GitTrusted => self.config.options.git_trusted.join("; "),
                Opt::IndexIgnore => self.config.options.index_ignore.join("; "),
                _ => self.config.options.editor.clone(),
            };
            self.editing = Some((opt, LineInput::new(&current)));
        }
    }

    fn picker_key(&mut self, key: KeyEvent) {
        let Some(picker) = &mut self.picker else {
            return;
        };
        match key.code {
            KeyCode::Up => picker.index = picker.index.saturating_sub(1),
            KeyCode::Down => picker.index = (picker.index + 1).min(THEMES.len() - 1),
            KeyCode::Enter => {
                self.config.theme = THEMES[picker.index].0.to_string();
                self.picker = None;
                return;
            }
            KeyCode::Esc => {
                self.picker = None;
                preview_theme(&self.config);
                return;
            }
            _ => return,
        }
        // Preview: the whole screen already shows the theme under the cursor.
        let preview = Config {
            theme: THEMES[picker.index].0.to_string(),
            ..self.config.clone()
        };
        preview_theme(&preview);
    }
}

/// Shows `config.theme` (with the colors overridden in `[colors]`).
fn preview_theme(config: &Config) {
    if let Ok(theme) = Theme::from_config(config) {
        config::set_theme(theme);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(s: &mut Settings, code: KeyCode) -> Outcome {
        s.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn letters_and_enter_change_options() {
        let mut s = Settings::new(Config::default(), None);
        press(&mut s, KeyCode::Char('c'));
        assert_eq!(s.config.options.date_format.as_str(), "dd/mm/yyyy");
        assert_eq!(s.selected, 2);
        press(&mut s, KeyCode::Down);
        press(&mut s, KeyCode::Enter);
        assert_eq!(s.config.options.number_format.as_str(), "1.234");

        press(&mut s, KeyCode::PageDown);
        assert_eq!((s.page, s.selected), (1, 0));
        press(&mut s, KeyCode::Char('a'));
        assert!(!s.config.options.show_hidden);
        press(&mut s, KeyCode::Char('4'));
        assert_eq!(s.page, 3);
        press(&mut s, KeyCode::Char('9'));
        assert_eq!(s.page, 3, "no such page");
        assert!(s.dirty());
    }

    #[test]
    fn j_on_page_2_toggles_viewer_decompress() {
        let mut s = Settings::new(Config::default(), None);
        assert!(s.config.options.viewer_decompress);
        press(&mut s, KeyCode::PageDown);
        press(&mut s, KeyCode::Char('j'));
        assert!(!s.config.options.viewer_decompress);
        press(&mut s, KeyCode::Char('j'));
        assert!(s.config.options.viewer_decompress);
    }

    #[test]
    fn k_on_page_2_cycles_legacy_charset() {
        use crate::config::LegacyCharset::*;
        let mut s = Settings::new(Config::default(), None);
        press(&mut s, KeyCode::PageDown);
        let mut seen = vec![s.config.options.legacy_charset];
        for _ in 0..4 {
            press(&mut s, KeyCode::Char('k'));
            seen.push(s.config.options.legacy_charset);
        }
        assert_eq!(seen, [Auto, Cp850, Cp1252, Cp437, Auto]);
    }

    #[test]
    fn l_on_page_2_cycles_viewer_max_size() {
        use crate::config::ViewerMaxSize::*;
        let mut s = Settings::new(Config::default(), None);
        press(&mut s, KeyCode::PageDown);
        let mut seen = vec![s.config.options.viewer_max_size];
        for _ in 0..5 {
            press(&mut s, KeyCode::Char('l'));
            seen.push(s.config.options.viewer_max_size);
        }
        assert_eq!(seen, [Auto, Mib16, Mib64, Mib256, Mib1024, Auto]);
    }

    #[test]
    fn editor_is_typed() {
        let mut s = Settings::new(Config::default(), None);
        press(&mut s, KeyCode::Char('a'));
        assert!(s.editing.is_some());
        for c in "nvim".chars() {
            press(&mut s, KeyCode::Char(c));
        }
        press(&mut s, KeyCode::Enter);
        assert_eq!(s.config.options.editor, "nvim");
        assert_eq!(Opt::Editor.value(&s.config), "nvim");

        press(&mut s, KeyCode::Char('b'));
        for c in "gio open".chars() {
            press(&mut s, KeyCode::Char(c));
        }
        press(&mut s, KeyCode::Enter);
        assert_eq!(s.config.options.opener, "gio open");
        assert_eq!(s.config.options.editor, "nvim");
    }

    fn type_in(s: &mut Settings, text: &str) {
        for c in text.chars() {
            press(s, KeyCode::Char(c));
        }
    }

    #[test]
    fn trusted_folders_start_empty_and_are_typed_with_a_separator() {
        let mut s = Settings::new(Config::default(), None);
        assert!(s.config.options.git_trusted.is_empty());
        assert_eq!(Opt::GitTrusted.value(&s.config), "(none: all are hostile)");

        let tmp = crate::testing::tempdir();
        let (a, b) = (tmp.path().join("a"), tmp.path().join("my b"));
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());
        press(&mut s, KeyCode::Char('k'));
        type_in(&mut s, &format!(" {a} ;; {b}; "));
        press(&mut s, KeyCode::Enter);
        assert!(s.editing.is_none());
        assert_eq!(s.config.options.git_trusted, [a, b]);
        assert_eq!(s.message, None);
        assert_eq!(Opt::GitTrusted.value(&s.config), format!("{a}; {b}"));

        // Opens with what it has, and emptying it trusts nothing again.
        press(&mut s, KeyCode::Char('k'));
        assert_eq!(s.editing.as_ref().unwrap().1.text, format!("{a}; {b}"));
        s.editing.as_mut().unwrap().1 = LineInput::new("");
        press(&mut s, KeyCode::Enter);
        assert!(s.config.options.git_trusted.is_empty());
    }

    #[test]
    fn index_ignore_is_typed_with_separator_and_warns_on_secrets() {
        let mut s = Settings::new(Config::default(), None);
        s.page = 3;
        press(&mut s, KeyCode::Char('e'));
        assert!(s.editing.is_some());
        s.editing.as_mut().unwrap().1 = LineInput::new(".git; target");
        press(&mut s, KeyCode::Enter);
        assert_eq!(s.config.options.index_ignore, [".git", "target"]);
        assert!(s.message.as_deref().unwrap().contains("Secrets"));
    }

    #[test]
    fn a_trusted_folder_that_means_nothing_is_refused() {
        let mut s = Settings::new(Config::default(), None);
        press(&mut s, KeyCode::Char('k'));
        type_in(&mut s, "~/a; projects");
        press(&mut s, KeyCode::Enter);
        assert!(s.editing.is_some(), "stays open to be fixed");
        assert!(s.config.options.git_trusted.is_empty());
        assert!(s.message.as_deref().unwrap().starts_with("projects: "));
        press(&mut s, KeyCode::Esc);
        assert!(s.editing.is_none());
        assert_eq!(s.message, None);
    }

    #[test]
    fn f3_saves_and_esc_asks_before_discarding() {
        let mut s = Settings::new(Config::default(), None);
        assert_eq!(
            press(&mut s, KeyCode::Esc),
            Outcome::Close,
            "nothing changed"
        );

        let mut s = Settings::new(Config::default(), None);
        press(&mut s, KeyCode::PageDown);
        press(&mut s, KeyCode::Char('a'));
        assert_eq!(press(&mut s, KeyCode::Esc), Outcome::Stay);
        assert!(s.message.as_deref().unwrap().starts_with("Unsaved changes"));
        match press(&mut s, KeyCode::F(3)) {
            Outcome::Save(c) => assert!(!c.options.show_hidden),
            other => panic!("{other:?}"),
        }
        press(&mut s, KeyCode::Esc);
        assert_eq!(press(&mut s, KeyCode::Esc), Outcome::Close);
    }

    #[test]
    fn f3_is_blocked_when_file_had_errors() {
        let mut s = Settings::new(Config::default(), Some("bad".into()));
        assert_eq!(press(&mut s, KeyCode::F(3)), Outcome::Stay);
        assert_eq!(s.message.as_deref(), Some("Cannot save: bad"));
    }

    #[test]
    fn f4_picks_a_theme() {
        let mut s = Settings::new(Config::default(), None);
        press(&mut s, KeyCode::F(4));
        assert_eq!(s.picker.as_ref().unwrap().index, 0);
        press(&mut s, KeyCode::Down);
        press(&mut s, KeyCode::Down);
        press(&mut s, KeyCode::Esc);
        assert_eq!(s.config.theme, "classic", "Esc keeps the old theme");

        press(&mut s, KeyCode::F(4));
        press(&mut s, KeyCode::Down);
        press(&mut s, KeyCode::Enter);
        assert_eq!(s.config.theme, "dark");
        assert!(s.picker.is_none());
    }

    #[test]
    fn every_option_shows_a_value_and_letters_are_unique() {
        let c = Config::default();
        for (_, items) in PAGES {
            let mut letters: Vec<char> = items.iter().map(|(l, ..)| *l).collect();
            letters.dedup();
            assert_eq!(letters.len(), items.len());
            for (_, _, opt) in *items {
                assert!(!opt.value(&c).is_empty());
            }
        }
    }
}
