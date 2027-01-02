//! Which program P plays a file with: the `[players]` table of the config
//! (docs/plans/players.md).
//!
//! Xylem decodes no sound: it gives the file to a program of the user's,
//! which runs in its frame as an editor does. Each key of the table is a list
//! of name patterns (as in `[editors]`), each value a command, to which the
//! file is added at the end. With no pattern for it, an audio file goes to
//! `mpv --no-video` when mpv is installed, and a video to mpv with
//! `--vo=tct`, which draws it in the frame with colored half blocks. Alt+P plays a video
//! with the whole terminal: `mpv --vo=kitty` where the terminal draws
//! pictures by Kitty's protocol, `--vo=sixel` where it draws Sixel,
//! `--vo=tct` elsewhere.
//!
//! The file may be hostile, and so may its name. The program is started
//! with its arguments, never through a shell, and the path is absolute, so it
//! cannot be read as an option. mpv also gets `--` before it, and options
//! that keep it from fetching what a file names: `--ytdl=no` (no yt-dlp for
//! what looks like an address) and `--load-unsafe-playlists=no` (a playlist
//! leads only to safe places). They go after the command's own, so that the
//! table cannot undo them.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

use crate::editors::Table;
use crate::shell::External;

/// The extensions of the audio files P plays with no `[players]` pattern.
const AUDIO: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "m4a", "m4b", "aac", "wav", "wma", "ape", "wv", "aif",
    "aiff", "mka",
];

/// The extensions of the videos P plays with no `[players]` pattern.
const VIDEO: &[&str] = &[
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "wmv", "flv", "mpg", "mpeg", "ts", "ogv", "3gp",
];

/// The command for audio files when the table has none for them.
const DEFAULT_AUDIO: &str = "mpv --no-video";

/// The command for videos when the table has none for them: in the frame,
/// in colored half blocks, each picture drawn at once, and with no status
/// line, which mpv would write over the picture.
const DEFAULT_VIDEO: &str = "mpv --vo=tct --vo-tct-buffering=frame --really-quiet";

/// The same for mpv 0.42 and later, which always writes a picture at once
/// and keeps `--vo-tct-buffering` only not to refuse it.
const DEFAULT_VIDEO_042: &str = "mpv --vo=tct --really-quiet";

/// Alt+P: a video with the whole terminal, in pictures or in half blocks.
const WHOLE_KITTY: &str = "mpv --vo=kitty --really-quiet";
const WHOLE_SIXEL: &str = "mpv --vo=sixel --really-quiet";

/// The version in the first line of `mpv --version` (`mpv v0.41.0
/// Copyright...`, `mpv 0.42.0-123-gabc`): its first two numbers.
fn version_in(line: &str) -> Option<(u32, u32)> {
    let text = line.strip_prefix("mpv ")?;
    let text = text.strip_prefix('v').unwrap_or(text);
    let mut numbers = text.split('.').map(|part| {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        (!digits.is_empty() && digits.len() <= 6)
            .then(|| digits.parse::<u32>().ok())
            .flatten()
    });
    Some((numbers.next()??, numbers.next()??))
}

/// The command for a video in half blocks, for the mpv of `version`.
fn video_for(version: Option<(u32, u32)>) -> &'static str {
    match version {
        Some(version) if version >= (0, 42) => DEFAULT_VIDEO_042,
        _ => DEFAULT_VIDEO,
    }
}

/// What mpv prints for `arg`, asked once a run of Xylem; empty when it
/// cannot be run. A test asks no program.
fn mpv_says(arg: &'static str, kept: &'static std::sync::OnceLock<String>) -> &'static str {
    kept.get_or_init(|| {
        if cfg!(test) {
            return String::new();
        }
        std::process::Command::new("mpv")
            .arg(arg)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
            .unwrap_or_default()
    })
}

/// The command for a video in half blocks with the mpv installed.
fn default_video() -> &'static str {
    static VERSION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let line = mpv_says("--version", &VERSION).lines().next().unwrap_or("");
    video_for(version_in(line))
}

/// The mpv installed draws Sixel (it is built with libsixel): `sixel` is
/// among its video outputs.
pub fn mpv_draws_sixel() -> bool {
    static OUTPUTS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    mpv_says("--vo=help", &OUTPUTS)
        .lines()
        .any(|line| line.split_whitespace().next() == Some("sixel"))
}

/// How Alt+P shows a video with the whole terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whole {
    /// Kitty's protocol.
    Kitty,
    /// Sixel, in a picture of this many pixels: said to mpv, which would
    /// take the pixels of the font, while a terminal may measure a Sixel on
    /// cells of another size (Windows Terminal: 10 by 20, always).
    Sixel { width: u32, height: u32 },
    /// Half blocks: the terminal draws no pictures, or by a way mpv has no
    /// output for (iTerm2's protocol).
    Blocks,
}

/// What a file is, for P, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Audio,
    Video,
}

/// Whether `name` is a song or a video, by its extension.
pub fn kind_of(name: &OsStr) -> Option<Kind> {
    let ext = Path::new(name).extension().and_then(OsStr::to_str)?;
    let is = |list: &[&str]| list.iter().any(|e| e.eq_ignore_ascii_case(ext));
    if is(AUDIO) {
        Some(Kind::Audio)
    } else if is(VIDEO) {
        Some(Kind::Video)
    } else {
        None
    }
}

/// The options mpv always gets, after the command's own.
const MPV_SAFE: &[&str] = &["--ytdl=no", "--load-unsafe-playlists=no"];

/// The table, ready to match.
#[derive(Debug, Clone, Default)]
pub struct Players {
    rules: Vec<(GlobSet, String)>,
}

impl Players {
    pub fn from_config(table: &Table) -> Result<Self, String> {
        let mut players = Players::default();
        for (key, command) in &table.0 {
            let mut set = GlobSetBuilder::new();
            for pattern in key.split_whitespace() {
                let glob = GlobBuilder::new(pattern)
                    .case_insensitive(true)
                    .literal_separator(true)
                    .build()
                    .map_err(|e| format!("[players]: invalid pattern '{pattern}': {}", e.kind()))?;
                set.add(glob);
            }
            let set = set.build().map_err(|e| format!("[players]: {e}"))?;
            match words(command) {
                Ok(w) if w.is_empty() => {
                    return Err(format!("[players]: '{key}' has an empty command"));
                }
                Ok(_) => {}
                Err(e) => return Err(format!("[players]: '{key}': {e}")),
            }
            players.rules.push((set, command.clone()));
        }
        Ok(players)
    }

    /// Whether P has something to do with a file named `name`: a pattern
    /// for it, a song or a video.
    pub fn plays(&self, name: &OsStr) -> bool {
        kind_of(name).is_some() || self.rules.iter().any(|(set, _)| set.is_match(name))
    }

    /// The command for a file named `name`: the first pattern that matches
    /// it, else mpv for a song or a video, when `mpv_installed` says it is
    /// there.
    pub fn command_for(
        &self,
        name: &OsStr,
        mpv_installed: impl FnOnce() -> bool,
    ) -> Result<&str, String> {
        if let Some((_, command)) = self.rules.iter().find(|(set, _)| set.is_match(name)) {
            return Ok(command);
        }
        let command = match kind_of(name) {
            Some(Kind::Audio) => DEFAULT_AUDIO,
            Some(Kind::Video) => default_video(),
            None => {
                return Err(
                    "P plays audio and video files, and those [players] names: O opens this one in its own program"
                        .into(),
                );
            }
        };
        if mpv_installed() {
            Ok(command)
        } else {
            Err(
                "No player: install mpv, or set one in [players] (O opens it in its own program)"
                    .into(),
            )
        }
    }
}

/// The command of Alt+P, a video with the whole terminal: mpv, in pictures
/// when `whole` says the terminal draws them by a way mpv has an output for,
/// else in half blocks. `mpv_sixel` says the mpv installed draws Sixel: one
/// that does not plays in half blocks, and the second value says so. Only
/// for videos, and only with mpv: the table is for P.
pub fn whole_command(
    name: &OsStr,
    mpv_installed: impl FnOnce() -> bool,
    whole: Whole,
    mpv_sixel: impl FnOnce() -> bool,
) -> Result<(String, Option<&'static str>), String> {
    if kind_of(name) != Some(Kind::Video) {
        return Err("Alt+P plays a video with the whole terminal: P plays this one".into());
    }
    if !mpv_installed() {
        return Err(
            "Alt+P plays videos with mpv: install it (O opens this one in its own program)".into(),
        );
    }
    Ok(match whole {
        Whole::Kitty => (WHOLE_KITTY.into(), None),
        Whole::Sixel { width, height } if mpv_sixel() => (
            format!("{WHOLE_SIXEL} --vo-sixel-width={width} --vo-sixel-height={height}"),
            None,
        ),
        Whole::Sixel { .. } => (
            default_video().into(),
            Some("This mpv draws no Sixel (it is built without libsixel): played in half blocks"),
        ),
        Whole::Blocks => (default_video().into(), None),
    })
}

/// The words of a command: split at spaces, with `'…'` and `"…"` keeping
/// theirs. No other character is special: there is no shell.
pub fn words(command: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote = None;
    for c in command.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                in_word = true;
            }
            None if c.is_whitespace() => {
                if in_word {
                    out.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            None => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if quote.is_some() {
        return Err("a quote is not closed".into());
    }
    if in_word {
        out.push(word);
    }
    Ok(out)
}

/// Whether `program` is mpv, by its name.
fn is_mpv(program: &str) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let name = name.strip_suffix(".exe").unwrap_or(name);
    name.eq_ignore_ascii_case("mpv")
}

/// The program that plays `file` with `command`, in the frame. `file` must
/// be absolute: a relative one might start with `-`.
pub fn external(command: &str, file: &Path, cwd: &Path) -> Result<External, String> {
    if !file.is_absolute() {
        return Err("P plays files by their whole path".into());
    }
    let mut words = words(command)?.into_iter();
    let Some(program) = words.next() else {
        return Err("[players]: empty command".into());
    };
    let mut args: Vec<OsString> = words.map(OsString::from).collect();
    if is_mpv(&program) {
        args.extend(MPV_SAFE.iter().map(OsString::from));
        args.push("--".into());
    }
    args.push(file.as_os_str().to_os_string());
    let mut line = OsString::from(command);
    line.push(" ");
    line.push(file.as_os_str());
    Ok(External {
        line,
        cwd: cwd.to_path_buf(),
        wait: false,
        file: Some(file.to_path_buf()),
        program: Some((OsString::from(program), args)),
    })
}

/// The most bytes of paths Ctrl+P gives mpv: Windows takes a command line
/// of up to 32 767 characters, macOS 1 MiB of arguments and environment.
#[cfg(windows)]
const PLAYLIST_MAX: usize = 30_000;
#[cfg(not(windows))]
const PLAYLIST_MAX: usize = 256 * 1024;

/// Ctrl+P: the tagged songs and videos, one after the other, in mpv. The
/// table is for P: a list goes to mpv only, in half blocks when it has a
/// video, else with no picture. Files that are neither are left out; the
/// second value says how many.
pub fn playlist<'a>(
    files: impl IntoIterator<Item = &'a Path>,
    cwd: &Path,
    mpv_installed: impl FnOnce() -> bool,
) -> Result<(External, usize), String> {
    let mut paths = Vec::new();
    let mut left_out = 0;
    let mut video = false;
    let mut bytes = 0;
    for file in files {
        let Some(kind) = file.file_name().and_then(kind_of) else {
            left_out += 1;
            continue;
        };
        if !file.is_absolute() {
            return Err("Ctrl+P plays files by their whole path".into());
        }
        bytes += file.as_os_str().len() + 1;
        if bytes > PLAYLIST_MAX {
            return Err(format!(
                "Ctrl+P plays up to {} KB of paths at a time: tag fewer files",
                PLAYLIST_MAX / 1000
            ));
        }
        video |= kind == Kind::Video;
        paths.push(file.as_os_str().to_os_string());
    }
    let Some(first) = paths.first() else {
        return Err("Ctrl+P plays the tagged songs and videos: none is tagged".into());
    };
    if !mpv_installed() {
        return Err("Ctrl+P plays the tagged files with mpv: install it".into());
    }
    let command = if video {
        default_video()
    } else {
        DEFAULT_AUDIO
    };
    let mut words = words(command)?.into_iter();
    let program = words.next().unwrap_or_default();
    let mut args: Vec<OsString> = words.map(OsString::from).collect();
    args.extend(MPV_SAFE.iter().map(OsString::from));
    args.push("--".into());
    let file = Path::new(first).to_path_buf();
    let count = paths.len();
    args.extend(paths);
    Ok((
        External {
            line: format!("{command} ({count} files)").into(),
            cwd: cwd.to_path_buf(),
            wait: false,
            file: Some(file),
            program: Some((OsString::from(program), args)),
        },
        left_out,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn ctrl_p_gives_mpv_the_songs_and_videos_after_the_safe_options() {
        let root = if cfg!(windows) { "C:\\m\\" } else { "/m/" };
        let files: Vec<PathBuf> = ["a.mp3", "--script=x.flac", "notes.txt", "b.ogg"]
            .iter()
            .map(|n| PathBuf::from(format!("{root}{n}")))
            .collect();
        let (ext, left_out) =
            playlist(files.iter().map(PathBuf::as_path), Path::new(root), || true).unwrap();
        assert_eq!(left_out, 1);
        let (program, args) = ext.program.unwrap();
        assert_eq!(program, "mpv");
        let args: Vec<_> = args.iter().map(|a| a.to_string_lossy()).collect();
        let dash = args.iter().position(|a| a == "--").unwrap();
        assert_eq!(
            args[..dash],
            ["--no-video", "--ytdl=no", "--load-unsafe-playlists=no"]
        );
        assert_eq!(args.len() - dash - 1, 3);
        assert!(args[dash + 2].ends_with("--script=x.flac"));
        assert_eq!(ext.file.unwrap(), files[0]);
    }

    #[test]
    fn ctrl_p_with_a_video_draws_it_and_with_nothing_says_so() {
        let root = if cfg!(windows) { "C:\\m\\" } else { "/m/" };
        let files = [
            PathBuf::from(format!("{root}a.mp3")),
            PathBuf::from(format!("{root}b.mkv")),
        ];
        let (ext, _) =
            playlist(files.iter().map(PathBuf::as_path), Path::new(root), || true).unwrap();
        let (_, args) = ext.program.unwrap();
        assert!(args.iter().any(|a| a == "--vo=tct"));
        let text = [PathBuf::from(format!("{root}t.txt"))];
        let none = playlist(text.iter().map(PathBuf::as_path), Path::new(root), || true);
        assert!(none.unwrap_err().contains("none is tagged"));
        let no_mpv = playlist(files.iter().map(PathBuf::as_path), Path::new(root), || {
            false
        });
        assert!(no_mpv.unwrap_err().contains("install"));
        let relative = [PathBuf::from("a.mp3")];
        assert!(
            playlist(
                relative.iter().map(PathBuf::as_path),
                Path::new(root),
                || true
            )
            .is_err()
        );
    }

    #[test]
    fn ctrl_p_stops_at_its_bound_of_paths() {
        let root = if cfg!(windows) { "C:\\m\\" } else { "/m/" };
        let long = "s".repeat(200);
        let files: Vec<PathBuf> = (0..PLAYLIST_MAX / 200 + 2)
            .map(|i| PathBuf::from(format!("{root}{long}{i}.mp3")))
            .collect();
        let err = playlist(files.iter().map(PathBuf::as_path), Path::new(root), || true);
        assert!(err.unwrap_err().contains("tag fewer"));
    }

    fn table(text: &str) -> Table {
        #[derive(serde::Deserialize)]
        struct T {
            players: Table,
        }
        toml::from_str::<T>(&format!("[players]\n{text}"))
            .unwrap()
            .players
    }

    fn players(text: &str) -> Players {
        Players::from_config(&table(text)).unwrap()
    }

    #[test]
    fn audio_goes_to_mpv_when_it_is_installed() {
        let p = Players::default();
        assert_eq!(
            p.command_for(OsStr::new("song.FLAC"), || true),
            Ok(DEFAULT_AUDIO)
        );
        let none = p.command_for(OsStr::new("song.mp3"), || false).unwrap_err();
        assert!(none.contains("install mpv"), "{none}");
        assert_eq!(
            p.command_for(OsStr::new("film.MKV"), || true),
            Ok(DEFAULT_VIDEO)
        );
        let text = p.command_for(OsStr::new("notes.txt"), || true).unwrap_err();
        assert!(text.contains("O opens"), "{text}");
    }

    #[test]
    fn alt_p_takes_videos_in_pictures_or_half_blocks() {
        let film = OsStr::new("film.webm");
        let command = |whole, sixel: bool| whole_command(film, || true, whole, move || sixel);
        assert_eq!(command(Whole::Kitty, false), Ok((WHOLE_KITTY.into(), None)));
        assert_eq!(
            command(Whole::Blocks, true),
            Ok((DEFAULT_VIDEO.into(), None))
        );
        // Sixel: the size of the picture is said to mpv.
        let sixel = Whole::Sixel {
            width: 1200,
            height: 580,
        };
        assert_eq!(
            command(sixel, true),
            Ok((
                "mpv --vo=sixel --really-quiet --vo-sixel-width=1200 --vo-sixel-height=580".into(),
                None
            ))
        );
        // An mpv built without it: half blocks, and it is said.
        let (fallback, note) = command(sixel, false).unwrap();
        assert_eq!(fallback, DEFAULT_VIDEO);
        assert!(note.unwrap().contains("libsixel"));
        assert!(whole_command(film, || false, Whole::Kitty, || true).is_err());
        let song = whole_command(OsStr::new("a.mp3"), || true, Whole::Kitty, || true).unwrap_err();
        assert!(song.contains("P plays this one"), "{song}");
    }

    #[test]
    fn the_frame_option_of_tct_goes_only_to_an_mpv_before_0_42() {
        assert_eq!(
            version_in("mpv v0.41.0 Copyright © 2000-2025 mpv"),
            Some((0, 41))
        );
        assert_eq!(
            version_in("mpv 0.42.0-123-gabcdef Copyright"),
            Some((0, 42))
        );
        assert_eq!(version_in("mpv v1.0"), Some((1, 0)));
        for none in [
            "",
            "mpv",
            "mpv v",
            "mpv vX.1",
            "mplayer 1.5",
            "mpv v0",
            "mpv v9999999.1",
        ] {
            assert_eq!(version_in(none), None, "{none:?}");
        }
        assert_eq!(video_for(Some((0, 41))), DEFAULT_VIDEO);
        assert_eq!(video_for(None), DEFAULT_VIDEO);
        assert_eq!(video_for(Some((0, 42))), DEFAULT_VIDEO_042);
        assert_eq!(video_for(Some((1, 0))), DEFAULT_VIDEO_042);
        assert!(!DEFAULT_VIDEO_042.contains("buffering"));
        // A test runs no mpv.
        assert_eq!(default_video(), DEFAULT_VIDEO);
        assert!(!mpv_draws_sixel());
    }

    #[test]
    fn kinds_by_extension() {
        assert_eq!(kind_of(OsStr::new("a.Opus")), Some(Kind::Audio));
        assert_eq!(kind_of(OsStr::new("b.mp4")), Some(Kind::Video));
        assert_eq!(kind_of(OsStr::new("c.pdf")), None);
        assert_eq!(kind_of(OsStr::new("mp3")), None);
    }

    #[test]
    fn the_table_wins_and_reaches_other_files() {
        let p = players("'*.mp3' = 'mpg123'\n'*.mkv *.mp4' = 'mpv --vo=tct'\n");
        assert_eq!(p.command_for(OsStr::new("a.mp3"), || true), Ok("mpg123"));
        assert_eq!(
            p.command_for(OsStr::new("b.MKV"), || false),
            Ok("mpv --vo=tct")
        );
        assert_eq!(
            p.command_for(OsStr::new("c.flac"), || true),
            Ok(DEFAULT_AUDIO)
        );
    }

    #[test]
    fn a_bad_table_is_refused() {
        assert!(Players::from_config(&table("'[' = 'mpv'\n")).is_err());
        assert!(Players::from_config(&table("'*.mp3' = '  '\n")).is_err());
        assert!(Players::from_config(&table("'*.mp3' = 'mpv \"x'\n")).is_err());
    }

    #[test]
    fn words_keep_quotes_and_nothing_else_is_special() {
        assert_eq!(
            words(r#"mpv  --title='a b' "c d"e $HOME;rm"#).unwrap(),
            ["mpv", "--title=a b", "c de", "$HOME;rm"]
        );
        assert_eq!(words("x ''").unwrap(), ["x", ""]);
        assert!(words("   ").unwrap().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn mpv_gets_its_safe_options_and_the_path_after_dashes() {
        let file = Path::new("/music/--script=x.lua");
        let ext = external("mpv --no-video --ytdl=yes", file, Path::new("/music")).unwrap();
        let (program, args) = ext.program.unwrap();
        assert_eq!(program, "mpv");
        assert_eq!(
            args,
            [
                "--no-video",
                "--ytdl=yes",
                "--ytdl=no",
                "--load-unsafe-playlists=no",
                "--",
                "/music/--script=x.lua",
            ]
            .map(OsString::from)
        );
        assert_eq!(ext.file.as_deref(), Some(file));
    }

    #[cfg(unix)]
    #[test]
    fn other_players_get_the_path_alone_and_any_bytes_of_it() {
        use std::os::unix::ffi::OsStrExt;
        let file = Path::new(OsStr::from_bytes(b"/m/a \xff'$(x).mp3"));
        let ext = external("/usr/bin/mpg123 -q", file, Path::new("/m")).unwrap();
        let (program, args) = ext.program.unwrap();
        assert_eq!(program, "/usr/bin/mpg123");
        assert_eq!(args, [OsString::from("-q"), file.as_os_str().to_owned()]);
    }

    #[test]
    fn a_relative_path_is_refused() {
        assert!(external("mpv", Path::new("-x.mp3"), Path::new(".")).is_err());
    }

    #[test]
    fn mpv_is_known_by_its_name() {
        assert!(is_mpv("mpv"));
        assert!(is_mpv("/usr/local/bin/mpv"));
        assert!(is_mpv(r"C:\Tools\MPV.exe"));
        assert!(!is_mpv("mpv-wrapper"));
        assert!(!is_mpv("ffplay"));
    }
}
