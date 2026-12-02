//! The `ar` container of a `.deb`: a list of members, each with a 60-byte
//! header. Every size comes from the file, so it is checked against what
//! remains before the data is sliced.

pub const MAGIC: &[u8] = b"!<arch>\n";
pub const HEADER: usize = 60;

pub struct Member<'a> {
    /// Without the padding spaces and the GNU trailing `/`.
    pub name: &'a [u8],
    /// Where the data starts in the file.
    #[allow(dead_code)] // Not read outside the tests yet.
    pub offset: usize,
    /// What exists of the data (all of it unless `cut`).
    pub data: &'a [u8],
    /// The header promised more than the file has.
    pub cut: bool,
}

/// The name and the data size of a member, from its 60-byte header.
pub fn parse_header(head: &[u8]) -> Result<(&[u8], u64), String> {
    if head.len() != HEADER || &head[58..60] != b"`\n" {
        return Err("bad ar header".to_string());
    }
    let size = std::str::from_utf8(&head[48..58])
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .ok_or_else(|| "bad ar member size".to_string())?;
    let mut name = head[..16].trim_ascii_end();
    if let Some(n) = name.strip_suffix(b"/") {
        name = n;
    }
    Ok((name, size))
}

pub fn members(data: &[u8]) -> impl Iterator<Item = Result<Member<'_>, String>> {
    let mut pos = 0usize;
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        if pos == 0 {
            if !data.starts_with(MAGIC) {
                done = true;
                return Some(Err("not an ar archive".to_string()));
            }
            pos = MAGIC.len();
        }
        if pos >= data.len() {
            done = true;
            return None;
        }
        let Some(head) = data.get(pos..pos + HEADER) else {
            done = true;
            return Some(Err("ar header cut".to_string()));
        };
        let (name, size) = match parse_header(head) {
            Ok(h) => h,
            Err(e) => {
                done = true;
                return Some(Err(e));
            }
        };
        let offset = pos + HEADER;
        let left = (data.len() - offset) as u64;
        let (take, cut) = if size > left {
            (left as usize, true)
        } else {
            (size as usize, false)
        };
        // Data is padded to an even size; `take <= left`, so this cannot overflow.
        pos = offset + take + (take & 1);
        if cut {
            done = true;
        }
        Some(Ok(Member {
            name,
            offset,
            data: &data[offset..offset + take],
            cut,
        }))
    })
}
