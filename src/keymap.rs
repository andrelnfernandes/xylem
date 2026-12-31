//! Key map: the defaults, the overrides from the config file and the
//! help text (F1). Everything is derived from the tables below.

use std::collections::HashMap;
use std::fmt;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::config::{Keys, Options};
use crate::input::Command;
use crate::pane::Focus;

/// Every command that can be bound to a key: its name in the config
/// file, the command and its description in the help.
const COMMANDS: &[(&str, Command, &str)] = &[
    ("up", Command::Up, "move up"),
    ("down", Command::Down, "move down"),
    ("page_up", Command::PageUp, "page up"),
    ("page_down", Command::PageDown, "page down"),
    ("home", Command::Home, "first line"),
    ("end", Command::End, "last line"),
    ("expand", Command::Expand, "log and expand directory"),
    (
        "collapse",
        Command::Collapse,
        "collapse directory (or go to parent)",
    ),
    (
        "release",
        Command::Release,
        "release the branch from memory (unlog it)",
    ),
    (
        "expand_all",
        Command::ExpandAll,
        "log and expand the whole branch",
    ),
    (
        "switch_window",
        Command::SwitchWindow,
        "switch between tree and file window",
    ),
    ("switch_pane", Command::SwitchPane, "switch split pane"),
    (
        "split",
        Command::Split,
        "split the screen in two panes (or back to one)",
    ),
    ("back", Command::Back, "back to tree / close archive"),
    ("filespec", Command::Filespec, "filespec: filter files"),
    (
        "seek",
        Command::Seek { tagged: false },
        "seeK: find files by words or by a SQL condition",
    ),
    (
        "seek_tagged",
        Command::Seek { tagged: true },
        "seeK among the tagged files",
    ),
    (
        "index_branch",
        Command::IndexBranch,
        "index the words of this branch, so that seeK finds them at once",
    ),
    ("showall", Command::Showall, "show all logged files"),
    (
        "showall_tagged",
        Command::ShowallTagged,
        "show the tagged logged files",
    ),
    ("branch", Command::Branch, "show all files in the branch"),
    ("view", Command::View, "view file (text/hex)"),
    (
        "relog",
        Command::Relog,
        "read the directory from disk again",
    ),
    (
        "tag",
        Command::Tag,
        "tag file (in the tree: all files here)",
    ),
    (
        "untag",
        Command::Untag,
        "untag file (in the tree: all files here)",
    ),
    (
        "tag_all",
        Command::TagAll,
        "tag all files in the list (tree: all logged)",
    ),
    (
        "untag_all",
        Command::UntagAll,
        "untag all files in the list (tree: all logged)",
    ),
    ("invert", Command::Invert, "invert tags"),
    (
        "copy",
        Command::Copy {
            tagged: false,
            paths: false,
        },
        "copy file",
    ),
    (
        "copy_tagged",
        Command::Copy {
            tagged: true,
            paths: false,
        },
        "copy tagged files",
    ),
    (
        "copy_tagged_paths",
        Command::Copy {
            tagged: true,
            paths: true,
        },
        "copy tagged files with paths",
    ),
    (
        "extract_tagged",
        Command::Extract {
            tagged: true,
            paths: false,
        },
        "inside an archive: extract the tagged files",
    ),
    (
        "extract_tagged_paths",
        Command::Extract {
            tagged: true,
            paths: true,
        },
        "inside an archive: extract the tagged files with paths",
    ),
    (
        "move",
        Command::Move {
            tagged: false,
            paths: false,
        },
        "move file",
    ),
    (
        "move_tagged",
        Command::Move {
            tagged: true,
            paths: false,
        },
        "move tagged files",
    ),
    (
        "move_tagged_paths",
        Command::Move {
            tagged: true,
            paths: true,
        },
        "move tagged files with paths",
    ),
    (
        "delete",
        Command::Delete {
            tagged: false,
            permanent: false,
        },
        "delete file (in the tree: empty directory)",
    ),
    (
        "delete_tagged",
        Command::Delete {
            tagged: true,
            permanent: false,
        },
        "delete tagged files",
    ),
    (
        "delete_permanent",
        Command::Delete {
            tagged: false,
            permanent: true,
        },
        "permanently delete file (without trash)",
    ),
    (
        "delete_tagged_permanent",
        Command::Delete {
            tagged: true,
            permanent: true,
        },
        "permanently delete tagged files (without trash)",
    ),
    (
        "oops",
        Command::Oops,
        "restore recently deleted file from trash (Oops!)",
    ),
    (
        "attributes",
        Command::Attributes { tagged: false },
        "change permissions",
    ),
    (
        "attributes_tagged",
        Command::Attributes { tagged: true },
        "change permissions of tagged files",
    ),
    (
        "rename",
        Command::Rename { tagged: false },
        "rename file or directory",
    ),
    (
        "rename_tagged",
        Command::Rename { tagged: true },
        "rename tagged files with mask",
    ),
    ("make_dir", Command::MakeDir, "make a subdirectory"),
    (
        "prune",
        Command::Prune,
        "delete directory with everything in it",
    ),
    (
        "graft",
        Command::Graft,
        "move directory with everything in it to another place",
    ),
    ("log", Command::Log, "open another directory in the pane"),
    (
        "log_here",
        Command::LogHere,
        "make this directory the root of the tree",
    ),
    (
        "compare",
        Command::Compare,
        "compare with the other pane and tag",
    ),
    ("jfc", Command::Jfc, "compare two files side by side"),
    (
        "hash",
        Command::Hash,
        "check the file against a hash pasted or found beside it",
    ),
    (
        "open",
        Command::OpenWith { tagged: false },
        "open file with its default program",
    ),
    (
        "open_tagged",
        Command::OpenWith { tagged: true },
        "open tagged files with their default programs",
    ),
    (
        "open_archive",
        Command::OpenArchive,
        "open an archive (zip, 7z, tar...) as a directory",
    ),
    (
        "compare_branch",
        Command::CompareBranch,
        "compare the branch with the other pane",
    ),
    ("parent", Command::Parent, "go to the parent directory"),
    ("edit", Command::Edit, "edit file"),
    (
        "play",
        Command::Play,
        "play an audio or video file (with mpv, or the player of [players])",
    ),
    (
        "play_whole",
        Command::PlayWhole,
        "play a video with the whole terminal",
    ),
    (
        "play_tagged",
        Command::PlayTagged,
        "play the tagged audio and video files, one after the other (mpv)",
    ),
    ("execute", Command::Execute, "execute a shell command"),
    (
        "terminal",
        Command::Terminal,
        "built-in terminal (the same key goes back to Xylem)",
    ),
    (
        "terminal_full",
        Command::TerminalFull,
        "built-in terminal in full screen (inside it: full screen / panel)",
    ),
    (
        "terminal_tagged",
        Command::TerminalTagged,
        "type the tagged files in the built-in terminal",
    ),
    (
        "git",
        Command::Git,
        "Git menu: status, log, diff, blame, add, unstage, commit",
    ),
    (
        "sort",
        Command::Sort,
        "sort files (name, ext, date, size; order)",
    ),
    (
        "settings",
        Command::Settings,
        "configuration: options and theme",
    ),
    (
        "search_tagged",
        Command::SearchTagged,
        "search text in tagged files (untags the others)",
    ),
    (
        "view_tagged",
        Command::ViewTagged,
        "view tagged files (N/P: next/previous, Space: next hit)",
    ),
    (
        "treespec",
        Command::Treespec,
        "go to a directory by typing its path (Tab, / complete)",
    ),
    (
        "fuzzy_find",
        Command::FuzzyFind,
        "find a folder (or a file of the list) by pieces of its name",
    ),
    (
        "usage",
        Command::Usage,
        "disk usage of the branch: folders and files by the space they take",
    ),
    (
        "duplicates",
        Command::Duplicates,
        "files and folders with the same contents, and the space they waste",
    ),
    (
        "views",
        Command::Views,
        "views of the list: Scan, Timeline, Table",
    ),
    (
        "view_scan",
        Command::ViewScan,
        "Scan: what in the list deserves a look (names, permissions, links)",
    ),
    (
        "view_timeline",
        Command::ViewTimeline,
        "Timeline: the list by the date its files changed",
    ),
    (
        "view_table",
        Command::ViewTable,
        "Table: the list in the table viewer, with its SQL filter",
    ),
    (
        "view_queries",
        Command::ViewQueries,
        "Queries: ready-made questions to ask the list",
    ),
    (
        "kbyte",
        Command::Kbyte,
        "show size or file count of each directory in the tree",
    ),
    (
        "autoview",
        Command::Autoview,
        "file list with the selected file's contents beside it",
    ),
    (
        "new_date",
        Command::NewDate { tagged: false },
        "change the modification date (in the tree: of the directory)",
    ),
    (
        "new_date_tagged",
        Command::NewDate { tagged: true },
        "change the modification date of the tagged files",
    ),
    (
        "batch",
        Command::Batch,
        "write a script or list with one line per tagged file",
    ),
    (
        "archive",
        Command::CreateArchive { tagged: false },
        "create a zip/tar archive with the file",
    ),
    (
        "archive_tagged",
        Command::CreateArchive { tagged: true },
        "create a zip/tar archive with the tagged files",
    ),
    (
        "clip",
        Command::Clipboard { tagged: false },
        "copy path to clipboard",
    ),
    (
        "clip_tagged",
        Command::Clipboard { tagged: true },
        "copy paths of tagged files to clipboard",
    ),
    (
        "clip_as",
        Command::ClipboardAs {
            tagged: false,
            form: None,
        },
        "copy the path in another form: name, folder, in quotes, file://",
    ),
    ("info", Command::Info, "details of the file or directory"),
    (
        "avail",
        Command::Avail,
        "mounted file systems and free space",
    ),
    ("stats", Command::Stats, "statistics of the pane"),
    ("help", Command::Help, "help about what you are doing"),
    (
        "file_display",
        Command::FileDisplay,
        "file window: names in columns, with size, details, owner, type, long names",
    ),
    (
        "tag_branch",
        Command::TagBranch,
        "tag the logged files of the branch",
    ),
    (
        "untag_branch",
        Command::UntagBranch,
        "untag the logged files of the branch",
    ),
    (
        "invert_branch",
        Command::InvertBranch,
        "invert the tags of the branch",
    ),
    ("left", Command::Left, "previous file (one column: page up)"),
    ("right", Command::Right, "next file (one column: page down)"),
    ("quit", Command::Quit, "quit"),
    (
        "quit_cd",
        Command::QuitChangeDir,
        "quit leaving the shell in the current directory (see README)",
    ),
    (
        "choose",
        Command::Choose,
        "with --chooser-file: choose the files (or the folder) and quit",
    ),
    (
        "bookmarks",
        Command::Bookmarks,
        "directory bookmarks list / manager",
    ),
    (
        "bookmark_jump",
        Command::BookmarkJump,
        "quick jump to directory bookmark",
    ),
    (
        "bookmark_set",
        Command::BookmarkSet,
        "save bookmark for current directory",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    Any,
    Tree,
    Files,
}

use Scope::{Any, Files, Tree};

/// The default keys. Ctrl+letter acts on the tagged files. Alt+letter is the
/// other version of a command, as in ZTreeWin: in the tree, the whole branch
/// (Prune, Release, Usage, Log as the root); in the file window, the tagged files with their
/// paths (Copy, Move); and the tools (Sort, File display, Bookmarks...).
const DEFAULT_KEYS: &[(&str, Scope, &str)] = &[
    ("up", Any, "up"),
    ("down", Any, "down"),
    ("pageup", Any, "page_up"),
    ("pagedown", Any, "page_down"),
    ("home", Any, "home"),
    ("end", Any, "end"),
    ("enter", Any, "switch_window"),
    ("tab", Any, "switch_pane"),
    ("f1", Any, "help"),
    ("alt+h", Any, "help"),
    ("f3", Any, "relog"),
    ("f2", Any, "relog"),
    ("space", Any, "down"),
    ("backspace", Any, "parent"),
    ("f8", Any, "split"),
    ("f7", Any, "autoview"),
    ("n", Any, "new_date"),
    ("ctrl+n", Files, "new_date_tagged"),
    ("ctrl+b", Files, "batch"),
    ("ctrl+g", Any, "git"),
    ("alt+i", Any, "info"),
    ("a", Tree, "avail"),
    ("?", Any, "stats"),
    ("f5", Files, "archive"),
    ("ctrl+f5", Files, "archive_tagged"),
    ("f10", Any, "quit"),
    ("f12", Any, "settings"),
    ("alt+f10", Any, "settings"),
    ("b", Any, "branch"),
    ("d", Any, "delete"),
    ("del", Any, "delete"),
    ("delete", Any, "delete"),
    ("shift+del", Any, "delete_permanent"),
    ("shift+delete", Any, "delete_permanent"),
    ("f", Any, "filespec"),
    ("k", Any, "seek"),
    ("ctrl+k", Any, "seek_tagged"),
    ("alt+n", Any, "index_branch"),
    ("i", Any, "invert"),
    ("q", Any, "quit"),
    ("alt+q", Any, "quit_cd"),
    ("r", Any, "rename"),
    ("ctrl+r", Any, "rename_tagged"),
    ("s", Any, "showall"),
    ("t", Any, "tag"),
    ("u", Any, "untag"),
    ("y", Any, "clip"),
    ("ctrl+insert", Any, "clip"),
    ("ctrl+y", Any, "clip_tagged"),
    ("alt+y", Any, "clip_as"),
    ("x", Any, "execute"),
    ("alt+x", Any, "terminal"),
    ("alt+z", Any, "terminal_full"),
    ("alt+o", Any, "terminal_tagged"),
    ("ctrl+a", Any, "attributes_tagged"),
    ("ctrl+c", Any, "copy_tagged"),
    ("ctrl+d", Any, "delete_tagged"),
    ("ctrl+e", Any, "extract_tagged"),
    ("ctrl+m", Any, "move_tagged"),
    ("ctrl+t", Any, "tag_all"),
    ("ctrl+u", Any, "untag_all"),
    ("ctrl+shift+del", Any, "delete_tagged_permanent"),
    ("ctrl+shift+delete", Any, "delete_tagged_permanent"),
    ("alt+shift+del", Any, "delete_tagged_permanent"),
    ("alt+shift+delete", Any, "delete_tagged_permanent"),
    ("ctrl+z", Any, "oops"),
    ("o", Tree, "oops"),
    ("alt+s", Any, "sort"),
    ("right", Tree, "expand"),
    ("plus", Tree, "expand"),
    ("left", Tree, "collapse"),
    ("minus", Tree, "release"),
    ("alt+r", Tree, "release"),
    ("*", Tree, "expand_all"),
    ("esc", Tree, "back"),
    ("c", Tree, "compare"),
    ("l", Tree, "log"),
    ("m", Tree, "make_dir"),
    ("alt+p", Tree, "prune"),
    ("alt+g", Tree, "graft"),
    ("alt+l", Any, "log_here"),
    ("ctrl+f7", Tree, "tag_branch"),
    ("ctrl+f8", Tree, "untag_branch"),
    ("ctrl+f9", Tree, "invert_branch"),
    ("alt+k", Any, "kbyte"),
    ("alt+u", Any, "usage"),
    ("alt+d", Any, "duplicates"),
    ("alt+v", Any, "views"),
    ("esc", Files, "back"),
    ("left", Files, "left"),
    ("right", Files, "right"),
    ("alt+f", Any, "file_display"),
    ("alt+c", Files, "copy_tagged_paths"),
    ("alt+e", Files, "extract_tagged_paths"),
    ("alt+m", Files, "move_tagged_paths"),
    ("alt+f5", Files, "open_archive"),
    ("ctrl+o", Files, "open_tagged"),
    ("ctrl+s", Files, "search_tagged"),
    ("ctrl+s", Tree, "showall_tagged"),
    ("\\", Any, "treespec"),
    // Not in ZTreeWin (there "/" is the same as "?"), but "/" is how
    // searching starts in less, vim and most Linux tools.
    ("/", Any, "treespec"),
    ("|", Any, "fuzzy_find"),
    ("ctrl+v", Files, "view_tagged"),
    ("alt+c", Tree, "compare_branch"),
    ("a", Files, "attributes"),
    ("c", Files, "copy"),
    ("e", Files, "edit"),
    ("j", Files, "jfc"),
    ("h", Files, "hash"),
    ("m", Files, "move"),
    ("o", Files, "open"),
    ("p", Files, "play"),
    ("alt+p", Files, "play_whole"),
    ("ctrl+p", Files, "play_tagged"),
    ("v", Files, "view"),
    ("f11", Any, "bookmarks"),
    ("alt+b", Any, "bookmarks"),
    ("'", Any, "bookmark_jump"),
    ("ctrl+f11", Any, "bookmark_set"),
    ("ctrl+b", Tree, "bookmark_set"),
];

/// The default keys and their commands, with the window each one works in
/// (`None`: both). For the test that every command is in a menu.
#[cfg(test)]
pub(crate) fn default_bindings() -> Vec<(&'static str, Option<Focus>, Command)> {
    DEFAULT_KEYS
        .iter()
        .filter_map(|(key, scope, name)| {
            let cmd = COMMANDS.iter().find(|(n, _, _)| n == name)?.1;
            let focus = match scope {
                Any => None,
                Tree => Some(Focus::Tree),
                Files => Some(Focus::Files),
            };
            Some((*key, focus, cmd))
        })
        .collect()
}

/// A key with modifiers, already normalized: lowercase letters, and only
/// Ctrl and Alt count (Shift is already part of the letter, except for Delete).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeySpec {
    code: KeyCode,
    mods: KeyModifiers,
}

impl KeySpec {
    /// The key and its modifiers.
    pub fn parts(&self) -> (KeyCode, KeyModifiers) {
        (self.code, self.mods)
    }

    pub fn from_event(key: KeyEvent) -> Self {
        let code = match key.code {
            KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
            other => other,
        };
        let mut mods = key.modifiers & (KeyModifiers::CONTROL | KeyModifiers::ALT);
        if code == KeyCode::Delete && key.modifiers.contains(KeyModifiers::SHIFT) {
            mods |= KeyModifiers::SHIFT;
        }
        KeySpec { code, mods }
    }

    /// `"x"`, `"F3"`, `"ctrl+r"`, `"alt+shift+x"` (Shift is ignored on letters),
    /// `"shift+del"`, `"plus"` for `+`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let lower = text.trim().to_lowercase();
        let (mods_part, key) = match lower.as_str() {
            "+" => ("", "+"),
            s if s.ends_with("++") => (&s[..s.len() - 2], "+"),
            s => s.rsplit_once('+').unwrap_or(("", s)),
        };
        let mut mods = KeyModifiers::NONE;
        for m in mods_part.split('+').filter(|m| !m.is_empty()) {
            match m {
                "ctrl" | "control" => mods |= KeyModifiers::CONTROL,
                "alt" | "meta" => mods |= KeyModifiers::ALT,
                "shift" => mods |= KeyModifiers::SHIFT,
                other => return Err(format!("unknown modifier '{other}' in '{text}'")),
            }
        }
        let code = match key {
            "enter" | "return" => KeyCode::Enter,
            "esc" | "escape" => KeyCode::Esc,
            "tab" => KeyCode::Tab,
            "backtab" => KeyCode::BackTab,
            "backspace" => KeyCode::Backspace,
            "delete" | "del" => KeyCode::Delete,
            "insert" | "ins" => KeyCode::Insert,
            "home" => KeyCode::Home,
            "end" => KeyCode::End,
            "pageup" | "pgup" => KeyCode::PageUp,
            "pagedown" | "pgdn" => KeyCode::PageDown,
            "up" => KeyCode::Up,
            "down" => KeyCode::Down,
            "left" => KeyCode::Left,
            "right" => KeyCode::Right,
            "space" => KeyCode::Char(' '),
            "plus" => KeyCode::Char('+'),
            "minus" => KeyCode::Char('-'),
            "quote" | "apostrophe" => KeyCode::Char('\''),
            k if k.len() > 1 && k.starts_with('f') => match k[1..].parse() {
                Ok(n @ 1..=24) => KeyCode::F(n),
                _ => return Err(format!("unknown key '{text}'")),
            },
            k => {
                let mut chars = k.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => KeyCode::Char(c),
                    _ => return Err(format!("unknown key '{text}'")),
                }
            }
        };
        if code != KeyCode::Delete {
            mods.remove(KeyModifiers::SHIFT);
        }
        Ok(KeySpec { code, mods })
    }
}

impl fmt::Display for KeySpec {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.mods.contains(KeyModifiers::CONTROL) {
            f.write_str("Ctrl+")?;
        }
        if self.mods.contains(KeyModifiers::ALT) {
            f.write_str("Alt+")?;
        }
        if self.mods.contains(KeyModifiers::SHIFT) {
            f.write_str("Shift+")?;
        }
        match self.code {
            KeyCode::Char(' ') => f.write_str("Space"),
            KeyCode::Char(c) => write!(f, "{}", c.to_ascii_uppercase()),
            KeyCode::F(n) => write!(f, "F{n}"),
            KeyCode::Enter => f.write_str("Enter"),
            KeyCode::Esc => f.write_str("Esc"),
            KeyCode::Tab => f.write_str("Tab"),
            KeyCode::BackTab => f.write_str("BackTab"),
            KeyCode::Delete => f.write_str("Del"),
            KeyCode::PageUp => f.write_str("PgUp"),
            KeyCode::PageDown => f.write_str("PgDn"),
            KeyCode::Up => f.write_str("↑"),
            KeyCode::Down => f.write_str("↓"),
            KeyCode::Left => f.write_str("←"),
            KeyCode::Right => f.write_str("→"),
            other => write!(f, "{other:?}"),
        }
    }
}

fn command_by_name(name: &str) -> Result<Option<Command>, String> {
    if name == "none" {
        return Ok(None);
    }
    // The names before seeK took the place of W and P.
    let name = match name {
        "where" | "search_box" => "seek",
        "where_tagged" | "search_box_tagged" => "seek_tagged",
        other => other,
    };
    COMMANDS
        .iter()
        .find(|(n, ..)| *n == name)
        .map(|(_, c, _)| Some(*c))
        .ok_or_else(|| format!("unknown command '{name}'"))
}

/// Key → command, per window. `None` unbinds the key.
#[derive(Debug, Clone)]
pub struct Keymap {
    maps: HashMap<Scope, HashMap<KeySpec, Option<Command>>>,
    /// Git commands are on (`git` in the configuration).
    git: bool,
}

impl Default for Keymap {
    fn default() -> Self {
        let mut keymap = Keymap {
            maps: HashMap::new(),
            git: false,
        };
        for (key, scope, name) in DEFAULT_KEYS {
            let spec = KeySpec::parse(key).expect("valid default key");
            let cmd = command_by_name(name).expect("valid default command");
            keymap.maps.entry(*scope).or_default().insert(spec, cmd);
        }
        keymap.drop_git();
        keymap
    }
}

impl Keymap {
    /// The defaults with the config file's overrides applied.
    pub fn from_config(keys: &Keys, options: &Options) -> Result<Self, String> {
        let mut keymap = Keymap::default();
        if options.git {
            keymap.git = true;
            for (key, scope, name) in DEFAULT_KEYS.iter().filter(|(.., n)| *n == "git") {
                let spec = KeySpec::parse(key).expect("valid default key");
                let cmd = command_by_name(name).expect("valid default command");
                keymap.maps.entry(*scope).or_default().insert(spec, cmd);
            }
        }
        if options.enter_views {
            let enter = KeySpec::parse("enter").expect("valid key");
            keymap
                .maps
                .entry(Files)
                .or_default()
                .insert(enter, Some(Command::View));
        }
        for (scope, table) in [(Any, &keys.any), (Tree, &keys.tree), (Files, &keys.files)] {
            let mut entries: Vec<_> = table.iter().collect();
            entries.sort();
            for (key, name) in entries {
                let spec = KeySpec::parse(key)?;
                let cmd = command_by_name(name)?;
                if scope == Any {
                    // An "any window" override also applies where the
                    // default was specific to one window.
                    for s in [Tree, Files] {
                        keymap.maps.entry(s).or_default().remove(&spec);
                    }
                }
                keymap.maps.entry(scope).or_default().insert(spec, cmd);
            }
        }
        if !keymap.git {
            keymap.drop_git();
        }
        Ok(keymap)
    }

    /// `xy --chooser-file`: Enter chooses, in the file window, or in the
    /// tree with `--chooser-dir` (docs/plans/chooser-file.md). Over what the
    /// config file put on Enter: that is what the mode is for.
    pub fn bind_choose(&mut self, dir: bool) {
        let enter = KeySpec::parse("enter").expect("valid key");
        let scope = if dir { Tree } else { Files };
        self.maps
            .entry(scope)
            .or_default()
            .insert(enter, Some(Command::Choose));
    }

    /// Git is off: no key opens its menu (and the help does not list it).
    fn drop_git(&mut self) {
        for map in self.maps.values_mut() {
            map.retain(|_, cmd| *cmd != Some(Command::Git));
        }
    }

    /// The command of a key written as in the config file (`"ctrl+n"`), as
    /// `lookup` would find it: what a menu entry does.
    pub fn lookup_text(&self, key: &str, focus: Focus) -> Option<Command> {
        let spec = KeySpec::parse(key).ok()?;
        self.lookup_spec(spec, focus)
    }

    pub fn lookup(&self, key: KeyEvent, focus: Focus) -> Option<Command> {
        self.lookup_spec(KeySpec::from_event(key), focus)
    }

    fn lookup_spec(&self, spec: KeySpec, focus: Focus) -> Option<Command> {
        let scope = match focus {
            Focus::Tree => Tree,
            Focus::Files => Files,
        };
        for s in [scope, Any] {
            if let Some(cmd) = self.maps.get(&s).and_then(|m| m.get(&spec)) {
                return *cmd;
            }
        }
        None
    }

    /// The key that runs `cmd` in the window `focus`, as shown on screen
    /// (`C`, `Ctrl+C`): the shortest of those `lookup` takes there.
    pub fn key_in(&self, cmd: Command, focus: Focus) -> Option<String> {
        let scope = match focus {
            Focus::Tree => Tree,
            Focus::Files => Files,
        };
        let mut keys: Vec<(String, KeySpec)> = [scope, Any]
            .iter()
            .filter_map(|s| self.maps.get(s))
            .flatten()
            .filter(|(_, c)| **c == Some(cmd))
            .filter(|(k, _)| self.lookup_spec(**k, focus) == Some(cmd))
            .map(|(k, _)| (k.to_string(), *k))
            .collect();
        keys.sort_by_key(|(k, _)| (k.len(), k.clone()));
        keys.into_iter().next().map(|(k, _)| k)
    }

    /// The key bound to `cmd` in both windows, as shown on screen (`Alt+X`).
    pub fn key_for(&self, cmd: Command) -> Option<String> {
        let mut keys: Vec<String> = self
            .maps
            .get(&Any)?
            .iter()
            .filter(|(_, c)| **c == Some(cmd))
            .map(|(k, _)| k.to_string())
            .collect();
        keys.sort_by_key(|k| (k.len(), k.clone()));
        keys.into_iter().next()
    }

    /// The keys currently in effect, per window: the "keys" topic of the
    /// help (K in the help).
    pub fn help_text(&self) -> String {
        let mut out =
            String::from("Change them in ~/.config/xylem/config.toml, see xy --default-config.\n");
        for (scope, title) in [
            (Tree, "TREE WINDOW"),
            (Files, "FILE WINDOW"),
            (Any, "BOTH WINDOWS"),
        ] {
            out.push_str(&format!("\n{title}\n"));
            let map = self.maps.get(&scope);
            for (_, cmd, desc) in COMMANDS {
                let mut keys: Vec<String> = map
                    .into_iter()
                    .flatten()
                    .filter(|(_, c)| **c == Some(*cmd))
                    .map(|(k, _)| k.to_string())
                    .collect();
                if keys.is_empty() {
                    continue;
                }
                keys.sort_by_key(|k| (k.len(), k.clone()));
                out.push_str(&format!("  {:<24}{desc}\n", keys.join(", ")));
            }
        }
        out.push_str(
            "\nFIXED KEYS\n  \
             F4 (or F9)              Ctrl/Alt menus; the next letter gets the modifier\n  \
             F6                      in Copy/Move of tagged files: with/without paths\n  \
             F7                      in Alt+C/Alt+M: paths from the disk root / tree root / current / below it\n  \
             F2                      in prompts that ask for a folder: pick it in a tree\n  \
             F11                     in Log, Copy and Move: choose a bookmark\n  \
             ↑, ↓                    in prompts: history\n  \
             F2, F4                  in search prompts: match case, text/hex (Ctrl+S: text+Unicode/text/hex)\n  \
             F2                      in tagged rename: cycles case (lower, upper, title)\n\n\
             BOOKMARKS (Alt+B, F11, ')\n  \
             ' + 0-9 / a-z           instant jump to bookmark\n  \
             ' + ' / Enter           open bookmarks manager\n  \
             ' + + / Ins             bookmark current directory\n  \
             Alt+B / F11             open bookmarks manager\n  \
             Ctrl+B (in tree)        bookmark current directory\n  \
             (in manager) Ins / +: add · Del / d: remove · F2: name · Enter / key: jump\n\n\
             TERMINAL (Alt+X; Alt+Z in full screen)\n  \
             (keys)                  go to the shell, except the terminal commands above\n  \
             Shift+PgUp / PgDn       scroll back through what went off the screen\n  \
             $XY_TAGGED              the tagged files, set on entering the terminal\n  \
             (bash: \"${XY_TAGGED[@]}\"; zsh, fish: $XY_TAGGED)\n  \
             exit                    closes the shell\n\n\
             VIEWER (V, Ctrl+V)\n  \
             F / B                   find from the start / backward from the end\n  \
             /, S / \\                find from this page forward / backward\n  \
             Space, + / -            next hit (in Ctrl+V, continues in the next files)\n  \
             &                       show only matching lines (F1 at the prompt: regex help)\n  \
             Ctrl+B                  a line of output per record or line shown\n  \
             N / P, Alt+Home/End     next / previous / first / last tagged file\n  \
             U                       untag the file being viewed\n  \
             H                       hex / text\n  \
             D                       dump: 64 bytes a row, as characters (O: codepage)\n  \
             E                       edit the file in the configured editor\n  \
             Y, Ctrl+Insert          copy file path to clipboard\n\n\
             NAVIGATION\n  \
             Shift+letter, 0-9       next directory / file starting with it\n",
        );
        if self.git {
            out.push_str(
                "\nGIT MENU (Ctrl+G; on the current file, the tagged ones, or the directory in the tree)\n  \
                 S / L / D / B           status / log / diff against HEAD / blame, in the viewer\n  \
                 A / U                   add / unstage\n  \
                 C                       commit (git's own editor)\n  \
                 Ctrl+D (in the viewer)  diff of a changed file since the last commit / back\n  \
                 File list               two-letter status before the name, as in git status --short\n",
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(code: KeyCode, mods: KeyModifiers, focus: Focus) -> Option<Command> {
        Keymap::default().lookup(KeyEvent::new(code, mods), focus)
    }

    #[test]
    fn maps_letters_by_window() {
        let none = KeyModifiers::NONE;
        assert_eq!(
            map(KeyCode::Char('m'), none, Focus::Tree),
            Some(Command::MakeDir)
        );
        assert_eq!(
            map(KeyCode::Char('M'), KeyModifiers::SHIFT, Focus::Files),
            Some(Command::Move {
                tagged: false,
                paths: false
            })
        );
        assert_eq!(
            map(KeyCode::Char('c'), none, Focus::Tree),
            Some(Command::Compare)
        );
        assert_eq!(map(KeyCode::Char('z'), none, Focus::Tree), None);
        assert_eq!(map(KeyCode::Up, KeyModifiers::CONTROL, Focus::Tree), None);
    }

    #[test]
    fn ctrl_means_tagged_and_alt_with_paths() {
        for (mods, paths) in [(KeyModifiers::CONTROL, false), (KeyModifiers::ALT, true)] {
            assert_eq!(
                map(KeyCode::Char('c'), mods, Focus::Files),
                Some(Command::Copy {
                    tagged: true,
                    paths
                })
            );
            assert_eq!(
                map(KeyCode::Char('m'), mods, Focus::Files),
                Some(Command::Move {
                    tagged: true,
                    paths
                })
            );
        }
        let ctrl = KeyModifiers::CONTROL;
        assert_eq!(
            map(KeyCode::Char('t'), ctrl, Focus::Tree),
            Some(Command::TagAll)
        );
    }

    #[test]
    fn alt_is_not_a_copy_of_ctrl() {
        let alt = KeyModifiers::ALT;
        // As in ZTreeWin: Alt+D, Alt+A, Alt+T are not the tagged versions.
        assert_eq!(map(KeyCode::Char('a'), alt, Focus::Files), None);
        assert_eq!(map(KeyCode::Char('t'), alt, Focus::Files), None);
        assert_eq!(
            map(KeyCode::Char('d'), alt, Focus::Files),
            Some(Command::Duplicates)
        );
        assert_eq!(
            map(KeyCode::Char('u'), alt, Focus::Tree),
            Some(Command::Usage)
        );
        assert_eq!(
            map(KeyCode::Char('r'), alt, Focus::Tree),
            Some(Command::Release)
        );
        // The old keys of Usage and Duplicates are gone.
        assert_eq!(map(KeyCode::Char('w'), alt, Focus::Tree), None);
        // Alt+Y came back for something else: the forms of a path.
        assert_eq!(
            map(KeyCode::Char('y'), alt, Focus::Tree),
            Some(Command::ClipboardAs {
                tagged: false,
                form: None
            })
        );
    }

    #[test]
    fn keys_follow_ztreewin() {
        let none = KeyModifiers::NONE;
        assert_eq!(map(KeyCode::F(3), none, Focus::Tree), Some(Command::Relog));
        assert_eq!(
            map(KeyCode::Char('c'), KeyModifiers::ALT, Focus::Tree),
            Some(Command::CompareBranch)
        );
        assert_eq!(
            map(KeyCode::Char('m'), KeyModifiers::ALT, Focus::Tree),
            None,
            "Mirror"
        );
        assert_eq!(
            map(KeyCode::F(5), KeyModifiers::ALT, Focus::Files),
            Some(Command::OpenArchive)
        );
        assert_eq!(
            map(
                KeyCode::F(5),
                KeyModifiers::ALT | KeyModifiers::SHIFT,
                Focus::Files
            ),
            Some(Command::OpenArchive)
        );
        assert_eq!(
            map(KeyCode::Char('o'), none, Focus::Files),
            Some(Command::OpenWith { tagged: false })
        );
        assert_eq!(
            map(KeyCode::Char('o'), KeyModifiers::CONTROL, Focus::Files),
            Some(Command::OpenWith { tagged: true })
        );
        assert_eq!(map(KeyCode::Left, none, Focus::Files), Some(Command::Left));
        assert_eq!(
            map(KeyCode::Right, none, Focus::Files),
            Some(Command::Right)
        );
        assert_eq!(
            map(KeyCode::Backspace, none, Focus::Tree),
            Some(Command::Parent)
        );
        assert_eq!(
            map(KeyCode::Char(' '), none, Focus::Files),
            Some(Command::Down)
        );
        assert_eq!(
            map(KeyCode::F(11), none, Focus::Tree),
            Some(Command::Bookmarks)
        );
        assert_eq!(
            map(KeyCode::F(11), none, Focus::Files),
            Some(Command::Bookmarks)
        );
        assert_eq!(
            map(KeyCode::Char('\''), none, Focus::Tree),
            Some(Command::BookmarkJump)
        );
        assert_eq!(
            map(KeyCode::F(11), KeyModifiers::CONTROL, Focus::Tree),
            Some(Command::BookmarkSet)
        );
        assert_eq!(
            map(KeyCode::Char('h'), KeyModifiers::ALT, Focus::Tree),
            Some(Command::Help)
        );
        assert_eq!(
            map(KeyCode::Char('h'), KeyModifiers::ALT, Focus::Files),
            Some(Command::Help)
        );
        assert_eq!(
            map(KeyCode::Char('b'), KeyModifiers::ALT, Focus::Tree),
            Some(Command::Bookmarks)
        );
        assert_eq!(
            map(KeyCode::Char('b'), KeyModifiers::ALT, Focus::Files),
            Some(Command::Bookmarks)
        );
        assert_eq!(
            map(KeyCode::Char('b'), KeyModifiers::CONTROL, Focus::Tree),
            Some(Command::BookmarkSet)
        );
        assert_eq!(
            map(KeyCode::Char('b'), KeyModifiers::CONTROL, Focus::Files),
            Some(Command::Batch)
        );
        assert_eq!(
            map(KeyCode::Char('r'), none, Focus::Files),
            Some(Command::Rename { tagged: false })
        );
        assert_eq!(
            map(KeyCode::Char('r'), KeyModifiers::CONTROL, Focus::Files),
            Some(Command::Rename { tagged: true })
        );
        // Alt+R is Release, as in ZTreeWin, and only in the tree.
        assert_eq!(
            map(KeyCode::Char('r'), KeyModifiers::ALT, Focus::Files),
            None
        );
    }

    #[test]
    fn parses_and_prints_keys() {
        let k = |s| KeySpec::parse(s).unwrap();
        assert_eq!(k("ctrl+r").to_string(), "Ctrl+R");
        assert_eq!(k("Alt+Shift+X").to_string(), "Alt+X");
        assert_eq!(k("F12").to_string(), "F12");
        assert_eq!(k("F11").to_string(), "F11");
        assert_eq!(k("ctrl+f11").to_string(), "Ctrl+F11");
        assert_eq!(k("'").to_string(), "'");
        assert_eq!(k("quote"), k("'"));
        assert_eq!(k("apostrophe"), k("'"));
        assert_eq!(k("+"), k("plus"));
        assert_eq!(k("ctrl++").to_string(), "Ctrl++");
        assert_eq!(k("pgdn"), k("pagedown"));
        assert!(KeySpec::parse("hyper+x").is_err());
        assert!(KeySpec::parse("f99").is_err());
        assert!(KeySpec::parse("xy").is_err());
    }

    #[test]
    fn config_overrides_defaults() {
        let keys = Keys {
            any: [("f3", "view"), ("c", "edit")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into(),
            tree: HashMap::new(),
            files: [("q", "none"), ("enter", "view")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into(),
        };
        let km = Keymap::from_config(&keys, &Options::default()).unwrap();
        let key = |c| KeyEvent::new(c, KeyModifiers::NONE);
        assert_eq!(
            km.lookup(key(KeyCode::F(3)), Focus::Files),
            Some(Command::View)
        );
        // "c" in any window beats the defaults of both windows.
        assert_eq!(
            km.lookup(key(KeyCode::Char('c')), Focus::Tree),
            Some(Command::Edit)
        );
        assert_eq!(
            km.lookup(key(KeyCode::Char('c')), Focus::Files),
            Some(Command::Edit)
        );
        // "none" unbinds; the rest stays default.
        assert_eq!(km.lookup(key(KeyCode::Char('q')), Focus::Files), None);
        assert_eq!(
            km.lookup(key(KeyCode::Char('q')), Focus::Tree),
            Some(Command::Quit)
        );
        assert_eq!(
            km.lookup(key(KeyCode::Enter), Focus::Files),
            Some(Command::View)
        );
        assert_eq!(
            km.lookup(key(KeyCode::Enter), Focus::Tree),
            Some(Command::SwitchWindow)
        );
    }

    #[test]
    fn enter_views_option() {
        let options = Options {
            enter_views: true,
            ..Options::default()
        };
        let km = Keymap::from_config(&Keys::default(), &options).unwrap();
        let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(km.lookup(enter, Focus::Files), Some(Command::View));
        assert_eq!(km.lookup(enter, Focus::Tree), Some(Command::SwitchWindow));
    }

    #[test]
    fn rejects_bad_config() {
        let bad = |k: &str, v: &str| Keys {
            any: HashMap::from([(k.to_string(), v.to_string())]),
            ..Keys::default()
        };
        assert!(
            Keymap::from_config(&bad("f3", "explode"), &Options::default())
                .unwrap_err()
                .contains("unknown command")
        );
        assert!(Keymap::from_config(&bad("hyper+x", "view"), &Options::default()).is_err());
    }

    #[test]
    fn help_lists_keys_in_use() {
        let keys = Keys {
            files: HashMap::from([("f3".to_string(), "view".to_string())]),
            ..Keys::default()
        };
        let help = Keymap::from_config(&keys, &Options::default())
            .unwrap()
            .help_text();
        assert!(help.contains("FILE WINDOW"));
        let view_line = help.lines().find(|l| l.contains("view file")).unwrap();
        assert!(
            view_line.contains("V") && view_line.contains("F3"),
            "{view_line}"
        );
        assert!(
            help.lines()
                .any(|l| l.starts_with("  Alt+C ") && l.contains("with paths"))
        );
    }

    #[test]
    fn git_key_only_when_enabled() {
        let ctrl_g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::CONTROL);
        let off = Keymap::default();
        assert_eq!(off.lookup(ctrl_g, Focus::Tree), None);
        assert!(!off.help_text().contains("GIT MENU"));

        let options = Options {
            git: true,
            ..Options::default()
        };
        let on = Keymap::from_config(&Keys::default(), &options).unwrap();
        assert_eq!(on.lookup(ctrl_g, Focus::Files), Some(Command::Git));
        assert!(on.help_text().contains("GIT MENU"));

        // Bound to another key in the file, but off: still nothing.
        let mut keys = Keys::default();
        keys.any.insert("alt+g".into(), "git".into());
        let km = Keymap::from_config(&keys, &Options::default()).unwrap();
        let alt_g = KeyEvent::new(KeyCode::Char('g'), KeyModifiers::ALT);
        assert_eq!(km.lookup(alt_g, Focus::Files), None);
    }

    /// The keys of 0.7, as the manual and the 0.8 notes give them to bring
    /// back. `[keys.any]` is enough, also for Alt+R in the tree, where the
    /// default (Release) is specific to the tree.
    #[test]
    fn the_alt_keys_of_0_7_can_be_brought_back() {
        // The block as the manual prints it, under [keys.any].
        let block = r#"
[any]
"alt+a" = "attributes_tagged"
"alt+d" = "delete_tagged"
"alt+r" = "rename_tagged"
"alt+t" = "tag_all"
"alt+u" = "untag_all"
"alt+w" = "usage"
"alt+y" = "duplicates"
"#;
        let keys: Keys = toml::from_str(block).unwrap();
        let km = Keymap::from_config(&keys, &Options::default()).unwrap();
        let alt = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::ALT);
        for focus in [Focus::Tree, Focus::Files] {
            for (c, cmd) in [
                ('a', Command::Attributes { tagged: true }),
                (
                    'd',
                    Command::Delete {
                        tagged: true,
                        permanent: false,
                    },
                ),
                ('r', Command::Rename { tagged: true }),
                ('t', Command::TagAll),
                ('u', Command::UntagAll),
                ('w', Command::Usage),
                ('y', Command::Duplicates),
            ] {
                assert_eq!(km.lookup(alt(c), focus), Some(cmd), "Alt+{c} in {focus:?}");
            }
        }
        // Release keeps `-` in the tree.
        let key = |c| KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
        assert_eq!(km.lookup(key('-'), Focus::Tree), Some(Command::Release));
    }

    #[test]
    fn every_command_has_a_default_key() {
        let options = Options {
            git: true,
            ..Options::default()
        };
        let km = Keymap::from_config(&Keys::default(), &options).unwrap();
        for (name, cmd, _) in COMMANDS {
            // Each view has the selector's key, and one of its own only if
            // the user gives it one.
            if matches!(
                cmd,
                Command::ViewScan
                    | Command::ViewTimeline
                    | Command::ViewTable
                    | Command::ViewQueries
            ) {
                continue;
            }
            // Choose takes Enter only with --chooser-file (`bind_choose`).
            if *cmd == Command::Choose {
                let mut km = Keymap::from_config(&Keys::default(), &options).unwrap();
                km.bind_choose(false);
                assert_eq!(km.lookup_text("enter", Focus::Files), Some(Command::Choose));
                continue;
            }
            let bound = km
                .maps
                .values()
                .any(|m| m.values().any(|c| *c == Some(*cmd)));
            assert!(bound, "{name} has no default key");
        }
    }
}
