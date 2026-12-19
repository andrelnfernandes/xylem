//! The forms a path is copied in (Alt+Y, docs/plans/swiss-knife.md): what
//! goes to the clipboard is made here, from the path alone.

use std::path::Path;

/// One way to write the path of a file for the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathForm {
    /// As `Y` copies it.
    Whole,
    Name,
    /// The folder the file is in.
    Folder,
    /// From the folder the window is in.
    Relative,
    /// In quotes, to paste on a shell's command line as one argument.
    Shell,
    /// `file:///home/me/a%20b.txt`.
    Url,
    /// On another machine: the path there, without `user@host:`.
    Remote,
}

impl PathForm {
    /// Those of a file of this machine, in the order of the menu.
    pub const LOCAL: [PathForm; 6] = [
        PathForm::Whole,
        PathForm::Name,
        PathForm::Folder,
        PathForm::Relative,
        PathForm::Shell,
        PathForm::Url,
    ];
    /// Those of a file of another machine or inside an archive: no
    /// address of a file there opens it.
    pub const ELSEWHERE: [PathForm; 5] = [
        PathForm::Whole,
        PathForm::Name,
        PathForm::Folder,
        PathForm::Relative,
        PathForm::Shell,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PathForm::Whole => "The whole path",
            PathForm::Name => "The name",
            PathForm::Folder => "The folder",
            PathForm::Relative => "From the current folder",
            PathForm::Shell => "In quotes, for a shell",
            PathForm::Url => "As a file:// address",
            PathForm::Remote => "The path on the other machine",
        }
    }
}

/// What joins the paths of several files: a shell takes them on one line.
pub fn separator(form: PathForm) -> &'static str {
    match form {
        PathForm::Shell => " ",
        _ => "\n",
    }
}

/// `path` in quotes for a shell. On Unix, single quotes, where nothing
/// means anything: a name with `$(...)`, a `;` or a line break pasted on a
/// command line stays one argument and runs nothing.
#[cfg(unix)]
pub fn for_shell(path: &str) -> String {
    String::from_utf8_lossy(&crate::shell::sh_quote(path.as_bytes())).into_owned()
}

/// `path` in quotes for a shell. On Windows, double quotes, which a name
/// there cannot have.
#[cfg(windows)]
pub fn for_shell(path: &str) -> String {
    format!("\"{path}\"")
}

/// `file://` and the path, with every byte that an address does not take
/// as it is written as `%XX`.
pub fn file_url(path: &Path) -> String {
    let mut out = String::from("file://");
    #[cfg(unix)]
    let bytes = {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().to_vec()
    };
    // `C:\Users\me` is `file:///C:/Users/me`.
    #[cfg(windows)]
    let bytes = {
        let text = path.to_string_lossy().replace('\\', "/");
        let text = text.strip_prefix("//?/").unwrap_or(&text).to_string();
        if text.starts_with('/') {
            text.into_bytes()
        } else {
            format!("/{text}").into_bytes()
        }
    };
    for b in bytes {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                out.push(b as char)
            }
            // The colon of a drive, on Windows.
            b':' if cfg!(windows) => out.push(':'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The path of a file in one form. `current` is the folder the window is
/// in; `remote`, the path on the other machine, when the file is on one.
pub fn written(form: PathForm, path: &Path, current: &Path, remote: Option<&str>) -> String {
    let whole = || path.to_string_lossy().into_owned();
    match form {
        PathForm::Whole => whole(),
        PathForm::Name => path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(whole),
        PathForm::Folder => path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(whole),
        PathForm::Relative => match path.strip_prefix(current) {
            Ok(rel) if rel.as_os_str().is_empty() => ".".into(),
            Ok(rel) => rel.to_string_lossy().into_owned(),
            Err(_) => whole(),
        },
        // A shell on the other machine takes the path there.
        PathForm::Shell => for_shell(remote.map(str::to_string).unwrap_or_else(whole).as_str()),
        PathForm::Url => file_url(path),
        PathForm::Remote => remote.map(str::to_string).unwrap_or_else(whole),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_written_in_each_form() {
        let sep = std::path::MAIN_SEPARATOR;
        let current = Path::new("data");
        let path = current.join("sub").join("a b.txt");
        let w = |form| written(form, &path, current, None);
        assert_eq!(w(PathForm::Whole), format!("data{sep}sub{sep}a b.txt"));
        assert_eq!(w(PathForm::Name), "a b.txt");
        assert_eq!(w(PathForm::Folder), format!("data{sep}sub"));
        assert_eq!(w(PathForm::Relative), format!("sub{sep}a b.txt"));
        // The current folder itself, and a path that is not under it.
        assert_eq!(written(PathForm::Relative, current, current, None), ".");
        assert_eq!(
            written(PathForm::Relative, Path::new("other"), current, None),
            "other"
        );
        // On another machine: the path there, and that one in the quotes.
        let there = Some("/home/me/a b.txt");
        let shown = Path::new("me@host:").join("a b.txt");
        assert_eq!(
            written(PathForm::Remote, &shown, current, there),
            "/home/me/a b.txt"
        );
        #[cfg(unix)]
        assert_eq!(
            written(PathForm::Shell, &shown, current, there),
            "'/home/me/a b.txt'"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_hostile_name_in_quotes_is_one_argument_and_runs_nothing() {
        for name in [
            "a b",
            "it's",
            "$(touch gone); rm -rf ~",
            "`id`",
            "two\nlines",
            "-rf",
            "",
        ] {
            let line = format!("printf '%s' {}", for_shell(name));
            let out = std::process::Command::new("sh")
                .arg("-c")
                .arg(&line)
                .output()
                .unwrap();
            assert_eq!(String::from_utf8_lossy(&out.stdout), name, "{line}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_address_of_a_file_keeps_only_what_an_address_takes() {
        use std::os::unix::ffi::OsStrExt;
        assert_eq!(
            file_url(Path::new("/home/me/a b#1?.txt")),
            "file:///home/me/a%20b%231%3F.txt"
        );
        assert_eq!(
            file_url(Path::new("/d/ação%.txt")),
            "file:///d/a%C3%A7%C3%A3o%25.txt"
        );
        // A name that is not UTF-8 goes byte by byte.
        let odd = std::ffi::OsStr::from_bytes(b"/d/\xff\n");
        assert_eq!(file_url(Path::new(odd)), "file:///d/%FF%0A");
    }
}
