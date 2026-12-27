//! Which program P plays a file with: the `[players]` table of the config
//! (docs/plans/players.md).
//!
//! Xylem decodes no sound: it gives the file to a program of the user's,
//! which runs in its frame as an editor does. Each key of the table is a list
//! of name patterns (as in `[editors]`), each value a command, to which the
//! file is added at the end. With no pattern for it, an audio file goes to
//! `mpv --no-video` when mpv is installed.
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

/// The command for audio files when the table has none for them.
const DEFAULT_AUDIO: &str = "mpv --no-video";

/// The options mpv always gets, after the command's own.
const MPV_SAFE: &[&str] = &["--ytdl=no", "--load-unsafe-playlists=no"];

/// Whether `name` is an audio file, by its extension.
pub fn is_audio(name: &OsStr) -> bool {
    Path::new(name)
        .extension()
        .and_then(OsStr::to_str)
        .is_some_and(|ext| AUDIO.iter().any(|a| a.eq_ignore_ascii_case(ext)))
}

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
    /// for it, or an audio file.
    pub fn plays(&self, name: &OsStr) -> bool {
        is_audio(name) || self.rules.iter().any(|(set, _)| set.is_match(name))
    }

    /// The command for a file named `name`: the first pattern that matches
    /// it, else mpv for an audio file, when `mpv_installed` says it is there.
    pub fn command_for(
        &self,
        name: &OsStr,
        mpv_installed: impl FnOnce() -> bool,
    ) -> Result<&str, String> {
        if let Some((_, command)) = self.rules.iter().find(|(set, _)| set.is_match(name)) {
            return Ok(command);
        }
        if !is_audio(name) {
            return Err(
                "P plays audio files, and those [players] names: O opens this one in its own program"
                    .into(),
            );
        }
        if mpv_installed() {
            Ok(DEFAULT_AUDIO)
        } else {
            Err("No player for audio: install mpv, or set one in [players] (O opens it in its own program)".into())
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let video = p.command_for(OsStr::new("film.mkv"), || true).unwrap_err();
        assert!(video.contains("O opens"), "{video}");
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
