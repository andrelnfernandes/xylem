//! RPM packages: the lead, the signature header and the main header, read in
//! memory. The payload (a compressed cpio) is never touched: `rpm` installs
//! the modes and owners of the header, so the header is the list that counts.

use std::collections::HashSet;

use super::limits::{MAX_FILES, PATH_MAX_LEN, RPM_HEADER_MAX, RPM_INDEX_MAX, SCRIPT_MAX};
use super::model::{
    FileEntry, FilesFrom, Format, Names, Package, Script, escape_bytes, long_name, names_cut,
    owner_name, package_path,
};

const LEAD_MAGIC: [u8; 4] = [0xed, 0xab, 0xee, 0xdb];
const LEAD: usize = 96;
const HEADER_MAGIC: [u8; 4] = [0x8e, 0xad, 0xe8, 0x01];
pub const MORE: &str = "the header goes past what was read: V reads more";
/// The signature, when the signature header was not read far enough to know.
const SIG_CUT: &str = "not read: the header goes past what was read";
const CHANGELOG_MAX: usize = 10;

const INT16: u32 = 3;
const INT32: u32 = 4;
const INT64: u32 = 5;
const STRING: u32 = 6;
const BIN: u32 = 7;
const STRING_ARRAY: u32 = 8;
const I18NSTRING: u32 = 9;

// Tags, as in rpm's rpmtag.h.
const NAME: u32 = 1000;
const VERSION: u32 = 1001;
const RELEASE: u32 = 1002;
const EPOCH: u32 = 1003;
const SUMMARY: u32 = 1004;
const SIZE: u32 = 1009;
const VENDOR: u32 = 1011;
const LICENSE: u32 = 1014;
const PACKAGER: u32 = 1015;
const URL: u32 = 1020;
const ARCH: u32 = 1022;
const FILESIZES: u32 = 1028;
const FILEMODES: u32 = 1030;
const FILELINKTOS: u32 = 1036;
const FILEFLAGS: u32 = 1037;
const FILEUSERNAME: u32 = 1039;
const FILEGROUPNAME: u32 = 1040;
const TRIGGERNAME: u32 = 1066;
const CHANGELOGTIME: u32 = 1080;
const CHANGELOGNAME: u32 = 1081;
const CHANGELOGTEXT: u32 = 1082;
const DIRINDEXES: u32 = 1116;
const BASENAMES: u32 = 1117;
const DIRNAMES: u32 = 1118;
const LONGFILESIZES: u32 = 5008;
const FILETRIGGERNAME: u32 = 5069;
const TRANSFILETRIGGERNAME: u32 = 5079;
// Signature header.
const DSAHEADER: u32 = 267;
const RSAHEADER: u32 = 268;
const SIG_PGP: u32 = 1002;
const SIG_GPG: u32 = 1005;

/// RPMFILE_CONFIG, from `%config`.
const FILE_CONFIG: u64 = 1;

/// Summary fields: (label, tag).
const SUMMARY_TAGS: &[(&str, u32)] = &[
    ("Name", NAME),
    ("Epoch", EPOCH),
    ("Version", VERSION),
    ("Release", RELEASE),
    ("Architecture", ARCH),
    ("Size", SIZE),
    ("Vendor", VENDOR),
    ("Packager", PACKAGER),
    ("License", LICENSE),
    ("URL", URL),
    ("Summary", SUMMARY),
];

const RELATIONS: &[(&str, u32)] = &[
    ("Requires", 1049),
    ("Provides", 1047),
    ("Conflicts", 1054),
    ("Obsoletes", 1090),
    ("Recommends", 5046),
    ("Suggests", 5049),
    ("Supplements", 5052),
    ("Enhances", 5055),
];

/// (name, body tag, program tag).
const SCRIPTS: &[(&str, u32, u32)] = &[
    ("%pretrans", 1151, 1153),
    ("%pre", 1023, 1085),
    ("%post", 1024, 1086),
    ("%preun", 1025, 1087),
    ("%postun", 1026, 1088),
    ("%posttrans", 1152, 1154),
];

/// The names of the tags read, for the "Reading" lines.
fn tag_name(tag: u32) -> String {
    const NAMES: &[(u32, &str)] = &[
        (NAME, "NAME"),
        (VERSION, "VERSION"),
        (RELEASE, "RELEASE"),
        (EPOCH, "EPOCH"),
        (SUMMARY, "SUMMARY"),
        (SIZE, "SIZE"),
        (VENDOR, "VENDOR"),
        (LICENSE, "LICENSE"),
        (PACKAGER, "PACKAGER"),
        (URL, "URL"),
        (ARCH, "ARCH"),
        (1023, "PREIN"),
        (1024, "POSTIN"),
        (1025, "PREUN"),
        (1026, "POSTUN"),
        (1151, "PRETRANS"),
        (1152, "POSTTRANS"),
        (1085, "PREINPROG"),
        (1086, "POSTINPROG"),
        (1087, "PREUNPROG"),
        (1088, "POSTUNPROG"),
        (1153, "PRETRANSPROG"),
        (1154, "POSTTRANSPROG"),
        (TRIGGERNAME, "TRIGGERNAME"),
        (FILETRIGGERNAME, "FILETRIGGERNAME"),
        (TRANSFILETRIGGERNAME, "TRANSFILETRIGGERNAME"),
        (BASENAMES, "BASENAMES"),
        (DIRNAMES, "DIRNAMES"),
        (DIRINDEXES, "DIRINDEXES"),
        (FILEMODES, "FILEMODES"),
        (FILEUSERNAME, "FILEUSERNAME"),
        (FILEGROUPNAME, "FILEGROUPNAME"),
        (FILESIZES, "FILESIZES"),
        (LONGFILESIZES, "LONGFILESIZES"),
        (FILELINKTOS, "FILELINKTOS"),
        (FILEFLAGS, "FILEFLAGS"),
        (1049, "REQUIRENAME"),
        (1047, "PROVIDENAME"),
        (1054, "CONFLICTNAME"),
        (1090, "OBSOLETENAME"),
        (5046, "RECOMMENDNAME"),
        (5049, "SUGGESTNAME"),
        (5052, "SUPPLEMENTNAME"),
        (5055, "ENHANCENAME"),
        (CHANGELOGTIME, "CHANGELOGTIME"),
        (CHANGELOGNAME, "CHANGELOGNAME"),
        (CHANGELOGTEXT, "CHANGELOGTEXT"),
    ];
    NAMES
        .iter()
        .find(|(t, _)| *t == tag)
        .map_or_else(|| format!("tag {tag}"), |(_, n)| n.to_string())
}

pub fn is_rpm(data: &[u8]) -> bool {
    data.starts_with(&LEAD_MAGIC)
}

#[derive(Clone, Copy)]
struct Entry {
    tag: u32,
    ty: u32,
    offset: u32,
    count: u32,
}

/// One header section: its index and what was read of its data block.
struct Header<'a> {
    what: &'static str,
    entries: Vec<Entry>,
    /// The data block, or its beginning when the header was cut.
    store: &'a [u8],
    /// The size the header declares for its data block.
    size: usize,
    /// The index or the block go past the bytes read.
    cut: bool,
}

/// Reads the header section at `at`. `Ok((header, Some(end)))` for a whole
/// one; `Ok((header, None))` for one that goes past the bytes read (only
/// when `cut`).
fn header<'a>(
    data: &'a [u8],
    at: usize,
    what: &'static str,
    cut: bool,
) -> Result<(Header<'a>, Option<usize>), String> {
    let rest = data.get(at..).unwrap_or_default();
    let truncated = || format!("the {what} is truncated");
    let mut h = Header {
        what,
        entries: Vec::new(),
        store: &[],
        size: 0,
        cut: true,
    };
    if rest.len() < 16 {
        if cut && HEADER_MAGIC.starts_with(&rest[..rest.len().min(4)]) {
            return Ok((h, None));
        }
        if rest.len() >= 4 && rest[..4] != HEADER_MAGIC {
            return Err(format!("the {what} is not an RPM header"));
        }
        return Err(truncated());
    }
    if rest[..4] != HEADER_MAGIC {
        return Err(format!("the {what} is not an RPM header"));
    }
    let nindex = u32::from_be_bytes([rest[8], rest[9], rest[10], rest[11]]) as usize;
    let hsize = u32::from_be_bytes([rest[12], rest[13], rest[14], rest[15]]) as u64;
    if nindex > RPM_INDEX_MAX {
        return Err(format!(
            "the {what} has {nindex} index entries, more than {RPM_INDEX_MAX}"
        ));
    }
    if hsize > RPM_HEADER_MAX {
        return Err(format!(
            "the {what} declares {hsize} bytes, more than {RPM_HEADER_MAX}"
        ));
    }
    // Both are capped: no overflow.
    let hsize = hsize as usize;
    let store_at = 16 + nindex * 16;
    let total = store_at + hsize;
    let whole = total <= rest.len();
    if !whole && !cut {
        return Err(truncated());
    }
    let shown = (rest.len() - 16) / 16;
    h.entries = rest[16..16 + 16 * nindex.min(shown)]
        .as_chunks::<16>()
        .0
        .iter()
        .map(|c| {
            let n = |i: usize| u32::from_be_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
            Entry {
                tag: n(0),
                ty: n(4),
                offset: n(8),
                count: n(12),
            }
        })
        .collect();
    h.store = rest
        .get(store_at..total.min(rest.len()))
        .unwrap_or_default();
    h.size = hsize;
    h.cut = !whole;
    Ok((h, whole.then_some(at + total)))
}

impl<'a> Header<'a> {
    fn find(&self, tag: u32) -> Option<Entry> {
        self.entries.iter().find(|e| e.tag == tag).copied()
    }

    fn bad(&self, e: &Entry, why: &str, reading: &mut Vec<String>) {
        reading.push(format!("{}: {} {why}, ignored", self.what, tag_name(e.tag)));
    }

    /// The bytes of `count` values of `width` bytes each. None when the tag
    /// is out of the block (said in `reading`) or past what was read.
    fn fixed(&self, e: &Entry, width: usize, reading: &mut Vec<String>) -> Option<&'a [u8]> {
        let off = e.offset as usize;
        if off >= self.size {
            self.bad(e, "starts outside the data block", reading);
            return None;
        }
        let end = (e.count as usize)
            .checked_mul(width)
            .and_then(|n| n.checked_add(off));
        match end {
            Some(end) if end <= self.size => self.store.get(off..end),
            _ => {
                self.bad(e, "runs past the data block", reading);
                None
            }
        }
    }

    /// Up to `limit` strings from the tag. None when there is nothing to use.
    fn strings(&self, e: &Entry, limit: usize, reading: &mut Vec<String>) -> Option<Vec<&'a [u8]>> {
        let off = e.offset as usize;
        if off >= self.size {
            self.bad(e, "starts outside the data block", reading);
            return None;
        }
        let mut rest = self.store.get(off..)?;
        let want = (e.count as usize).min(limit);
        let mut out = Vec::new();
        while out.len() < want {
            let Some(i) = rest.iter().position(|&c| c == 0) else {
                if !self.cut {
                    self.bad(e, "has a string that does not end in the block", reading);
                }
                return None;
            };
            out.push(&rest[..i]);
            rest = &rest[i + 1..];
        }
        Some(out)
    }

    /// One string: STRING, the first of I18NSTRING, or the first of a
    /// STRING_ARRAY.
    fn string(&self, tag: u32, reading: &mut Vec<String>) -> Option<&'a [u8]> {
        let e = self.find(tag)?;
        if !matches!(e.ty, STRING | I18NSTRING | STRING_ARRAY) {
            self.bad(&e, &format!("has type {}", e.ty), reading);
            return None;
        }
        self.strings(&e, 1, reading)?.into_iter().next()
    }

    /// A list of strings, at most `limit` (`reading` says when there were
    /// more).
    fn string_list(
        &self,
        tag: u32,
        limit: usize,
        reading: &mut Vec<String>,
    ) -> Option<Vec<&'a [u8]>> {
        let e = self.find(tag)?;
        if !matches!(e.ty, STRING | STRING_ARRAY | I18NSTRING) {
            self.bad(&e, &format!("has type {}", e.ty), reading);
            return None;
        }
        let e = if e.ty == STRING_ARRAY {
            e
        } else {
            Entry { count: 1, ..e }
        };
        let list = self.strings(&e, limit, reading)?;
        if limit == MAX_FILES && e.count as usize > limit {
            reading.push(format!(
                "{}: only the first {limit} values of {} read",
                self.what,
                tag_name(tag)
            ));
        }
        Some(list)
    }

    /// Integers of any width, at most `MAX_FILES`.
    fn ints(&self, tag: u32, reading: &mut Vec<String>) -> Option<Vec<u64>> {
        let e = self.find(tag)?;
        let width = match e.ty {
            INT16 => 2,
            INT32 => 4,
            INT64 => 8,
            ty => {
                self.bad(&e, &format!("has type {ty}"), reading);
                return None;
            }
        };
        let bytes = self.fixed(&e, width, reading)?;
        if e.count as usize > MAX_FILES {
            reading.push(format!(
                "{}: only the first {MAX_FILES} values of {} read",
                self.what,
                tag_name(tag)
            ));
        }
        Some(
            bytes
                .chunks_exact(width)
                .take(MAX_FILES)
                .map(|c| c.iter().fold(0u64, |n, &b| n << 8 | u64::from(b)))
                .collect(),
        )
    }

    fn bin(&self, tag: u32, reading: &mut Vec<String>) -> Option<Result<&'a [u8], ()>> {
        let e = self.find(tag)?;
        if e.ty != BIN {
            return Some(Err(()));
        }
        Some(self.fixed(&e, 1, reading).ok_or(()))
    }
}

pub fn read_head(data: &[u8], cut: bool) -> Result<Package, String> {
    let mut pkg = Package::new(Format::Rpm, FilesFrom::RpmHeader);
    if data.len() >= LEAD_MAGIC.len() && !is_rpm(data) {
        return Err("not an RPM package".to_string());
    }
    if let Some(&v) = data.get(4)
        && !matches!(v, 3 | 4)
    {
        return Err(format!("RPM format version {v} is not read"));
    }
    if data.len() < LEAD {
        if cut {
            pkg.signature = Some(SIG_CUT.to_string());
            pkg.reading.push(MORE.to_string());
            return Ok(pkg);
        }
        return Err("the lead is truncated".to_string());
    }

    let (sig, end) = header(data, LEAD, "signature header", cut)?;
    pkg.signature = signature(&sig);
    let Some(end) = end else {
        pkg.reading.push(MORE.to_string());
        return Ok(pkg);
    };
    // The signature header is padded to a multiple of 8.
    let at = end.next_multiple_of(8);
    let (main, _) = if at > data.len() {
        if !cut {
            return Err("the header is truncated".to_string());
        }
        (
            Header {
                what: "header",
                entries: Vec::new(),
                store: &[],
                size: 0,
                cut: true,
            },
            None,
        )
    } else {
        header(data, at, "header", cut)?
    };
    read_main(&main, &mut pkg);
    if main.cut {
        pkg.reading.push(MORE.to_string());
    }
    Ok(pkg)
}

fn read_main(h: &Header, pkg: &mut Package) {
    let reading = &mut pkg.reading;
    for (label, tag) in SUMMARY_TAGS {
        let v = match *tag {
            EPOCH => h
                .ints(EPOCH, reading)
                .and_then(|v| v.first().map(u64::to_string)),
            SIZE => h
                .ints(SIZE, reading)
                .and_then(|v| v.first().map(|n| format!("{n} bytes"))),
            t => h.string(t, reading).map(escape_bytes),
        };
        if let Some(v) = v {
            pkg.summary.push((label.to_string(), v));
        }
    }

    for (name, body_tag, prog_tag) in SCRIPTS {
        let body = h.string(*body_tag, reading);
        // STRING, or a STRING_ARRAY whose first element is the program.
        let prog = h.string(*prog_tag, reading).map(escape_bytes);
        if body.is_none() && prog.is_none() {
            continue;
        }
        pkg.scripts
            .push(script(name, body.unwrap_or_default(), prog));
    }

    let mut seen: HashSet<&[u8]> = HashSet::new();
    for tag in [TRIGGERNAME, FILETRIGGERNAME, TRANSFILETRIGGERNAME] {
        for t in h.string_list(tag, MAX_FILES, reading).unwrap_or_default() {
            if seen.insert(t) {
                pkg.triggers.push(escape_bytes(t));
            }
        }
    }

    for (label, tag) in RELATIONS {
        let list: Vec<String> = h
            .string_list(*tag, MAX_FILES, reading)
            .unwrap_or_default()
            .into_iter()
            .map(escape_bytes)
            .collect();
        if !list.is_empty() {
            pkg.relations.push((label.to_string(), list));
        }
    }

    read_files(h, pkg);

    let reading = &mut pkg.reading;
    let times = h.ints(CHANGELOGTIME, reading).unwrap_or_default();
    let names = h
        .string_list(CHANGELOGNAME, CHANGELOG_MAX, reading)
        .unwrap_or_default();
    let texts = h
        .string_list(CHANGELOGTEXT, CHANGELOG_MAX, reading)
        .unwrap_or_default();
    for ((t, n), x) in times.iter().zip(&names).zip(&texts).take(CHANGELOG_MAX) {
        let date = i64::try_from(*t)
            .ok()
            .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
            .map_or_else(|| t.to_string(), |d| d.format("%a %b %d %Y").to_string());
        pkg.changelog
            .push(format!("* {date} {}\n{}", escape_bytes(n), escape_bytes(x)));
    }
}

fn script(name: &str, body: &[u8], interpreter: Option<String>) -> Script {
    let mut cut = body.len() > SCRIPT_MAX;
    let mut body = escape_bytes(&body[..body.len().min(SCRIPT_MAX)]);
    if body.len() > SCRIPT_MAX {
        let mut end = SCRIPT_MAX;
        while !body.is_char_boundary(end) {
            end -= 1;
        }
        body.truncate(end);
        cut = true;
    }
    Script {
        name: name.to_string(),
        interpreter: interpreter.filter(|s| !s.is_empty()),
        body,
        cut,
    }
}

fn read_files(h: &Header, pkg: &mut Package) {
    let reading = &mut pkg.reading;
    let Some(bases) = h.string_list(BASENAMES, MAX_FILES, reading) else {
        return;
    };
    let dirs = h.string_list(DIRNAMES, MAX_FILES, reading);
    let indexes = h.ints(DIRINDEXES, reading);
    let (Some(dirs), Some(indexes)) = (dirs, indexes) else {
        if !h.cut {
            reading.push("header: no DIRNAMES or DIRINDEXES, file list not read".to_string());
        }
        return;
    };
    if indexes.iter().any(|&i| i >= dirs.len() as u64) {
        reading.push("header: DIRINDEXES points outside DIRNAMES, file list not read".to_string());
        return;
    }
    let modes = h.ints(FILEMODES, reading);
    let users = h.string_list(FILEUSERNAME, MAX_FILES, reading);
    let groups = h.string_list(FILEGROUPNAME, MAX_FILES, reading);
    let sizes = h
        .ints(LONGFILESIZES, reading)
        .or_else(|| h.ints(FILESIZES, reading));
    let links = h.string_list(FILELINKTOS, MAX_FILES, reading);
    let flags = h.ints(FILEFLAGS, reading);

    let lengths = [
        Some(bases.len()),
        Some(indexes.len()),
        modes.as_ref().map(Vec::len),
        users.as_ref().map(Vec::len),
        groups.as_ref().map(Vec::len),
        sizes.as_ref().map(Vec::len),
        links.as_ref().map(Vec::len),
        flags.as_ref().map(Vec::len),
    ];
    let n = lengths.iter().flatten().min().copied().unwrap_or(0);
    if lengths.iter().flatten().any(|&l| l != n) {
        reading.push(format!(
            "header: the file arrays have different lengths, {n} files read"
        ));
    }
    let text = |v: &Option<Vec<&[u8]>>, i: usize, f: &dyn Fn(&[u8]) -> String| {
        v.as_ref().map(|v| v[i]).filter(|s| !s.is_empty()).map(f)
    };
    // Many files may share one long folder name: whether it is UTF-8 is
    // known once, and only what the path keeps of it is copied.
    let dirs_utf8: Vec<bool> = dirs
        .iter()
        .map(|d| std::str::from_utf8(d).is_ok())
        .collect();
    let mut names = Names::default();
    let mut raw = Vec::with_capacity(PATH_MAX_LEN + 1);
    for i in 0..n {
        let d = indexes[i] as usize;
        // One byte past the cap, so the cut is seen.
        raw.clear();
        raw.extend_from_slice(&dirs[d][..dirs[d].len().min(PATH_MAX_LEN + 1)]);
        let room = PATH_MAX_LEN + 1 - raw.len();
        raw.extend_from_slice(&bases[i][..bases[i].len().min(room)]);
        let f = FileEntry {
            path: long_name(&raw, package_path),
            mode: modes.as_ref().map(|m| m[i] as u32),
            user: text(&users, i, &owner_name),
            group: text(&groups, i, &owner_name),
            size: sizes.as_ref().map(|s| s[i]),
            link: text(&links, i, &|l| long_name(l, escape_bytes)),
            config: flags.as_ref().is_some_and(|f| f[i] & FILE_CONFIG != 0),
            not_utf8: !dirs_utf8[d] || std::str::from_utf8(bases[i]).is_err(),
        };
        if !names.take(&f) {
            reading.push(format!("header: {}", names_cut(pkg.files.len())));
            break;
        }
        pkg.files.push(f);
    }
}

/// The signature, from the first of the tags that hold one. None when the
/// package has none; `SIG_CUT` when the header was cut before one showed.
fn signature(h: &Header) -> Option<String> {
    // Problems of the signature header are not the reader's business: an
    // unreadable signature says so in its own line.
    let mut ignored = Vec::new();
    for tag in [RSAHEADER, DSAHEADER, SIG_PGP, SIG_GPG] {
        match h.bin(tag, &mut ignored) {
            Some(Ok(b)) => return Some(signature_text(b)),
            Some(Err(())) => return Some("present, not read".to_string()),
            None => {}
        }
    }
    // A cut signature header only says that no signature was seen so far.
    h.cut.then(|| SIG_CUT.to_string())
}

fn pubkey_name(n: u8) -> String {
    match n {
        1..=3 => "RSA".into(),
        16 | 20 => "Elgamal".into(),
        17 => "DSA".into(),
        18 => "ECDH".into(),
        19 => "ECDSA".into(),
        22 => "EdDSA".into(),
        27 => "Ed25519".into(),
        28 => "Ed448".into(),
        n => format!("algorithm {n}"),
    }
}

fn hash_name(n: u8) -> String {
    match n {
        1 => "MD5".into(),
        2 => "SHA1".into(),
        3 => "RIPEMD160".into(),
        8 => "SHA256".into(),
        9 => "SHA384".into(),
        10 => "SHA512".into(),
        11 => "SHA224".into(),
        12 => "SHA3-256".into(),
        14 => "SHA3-512".into(),
        n => format!("hash {n}"),
    }
}

/// "RSA/SHA256, key ID 0123456789abcdef, not verified" from an OpenPGP
/// signature packet; "present, not read" for anything else.
pub fn signature_text(bin: &[u8]) -> String {
    match pgp_signature(bin) {
        Some((alg, hash, id)) => {
            let id: String = id.iter().map(|b| format!("{b:02x}")).collect();
            format!(
                "{}/{}, key ID {id}, not verified",
                pubkey_name(alg),
                hash_name(hash)
            )
        }
        None => "present, not read".to_string(),
    }
}

/// The body of the first OpenPGP packet, when it is a signature (tag 2).
fn pgp_packet(bin: &[u8]) -> Option<&[u8]> {
    let (&first, rest) = bin.split_first()?;
    if first & 0x80 == 0 {
        return None;
    }
    let (tag, len, rest) = if first & 0x40 == 0 {
        // Old format.
        let (len, rest) = match first & 3 {
            0 => (usize::from(*rest.first()?), rest.get(1..)?),
            1 => (
                usize::from(u16::from_be_bytes([*rest.first()?, *rest.get(1)?])),
                rest.get(2..)?,
            ),
            2 => (
                u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize,
                rest.get(4..)?,
            ),
            _ => (rest.len(), rest),
        };
        ((first >> 2) & 0xf, len, rest)
    } else {
        // New format; partial lengths are not read.
        let o1 = usize::from(*rest.first()?);
        let (len, rest) = match o1 {
            0..=191 => (o1, rest.get(1..)?),
            192..=223 => (
                (o1 - 192) * 256 + usize::from(*rest.get(1)?) + 192,
                rest.get(2..)?,
            ),
            255 => (
                u32::from_be_bytes(rest.get(1..5)?.try_into().ok()?) as usize,
                rest.get(5..)?,
            ),
            _ => return None,
        };
        (first & 0x3f, len, rest)
    };
    if tag != 2 {
        return None;
    }
    rest.get(..len)
}

/// (public key algorithm, hash algorithm, key ID) of a v3 or v4 signature.
fn pgp_signature(bin: &[u8]) -> Option<(u8, u8, [u8; 8])> {
    let body = pgp_packet(bin)?;
    match *body.first()? {
        3 => {
            // version, 5, type, time (4), key ID (8), public key, hash.
            if *body.get(1)? != 5 {
                return None;
            }
            let id: [u8; 8] = body.get(7..15)?.try_into().ok()?;
            Some((*body.get(15)?, *body.get(16)?, id))
        }
        4 => {
            let alg = *body.get(2)?;
            let hash = *body.get(3)?;
            let hashed_len = usize::from(u16::from_be_bytes([*body.get(4)?, *body.get(5)?]));
            let hashed = body.get(6..6 + hashed_len)?;
            let at = 6 + hashed_len;
            let unhashed_len =
                usize::from(u16::from_be_bytes([*body.get(at)?, *body.get(at + 1)?]));
            let unhashed = body.get(at + 2..at + 2 + unhashed_len)?;
            let mut fingerprint = None;
            for area in [hashed, unhashed] {
                for (ty, data) in subpackets(area)? {
                    match ty {
                        16 => {
                            let id: [u8; 8] = data.try_into().ok()?;
                            return Some((alg, hash, id));
                        }
                        // Version 4 key, 20-byte fingerprint.
                        33 if data.len() == 21 && data[0] == 4 => {
                            fingerprint = data[13..21].try_into().ok();
                        }
                        _ => {}
                    }
                }
            }
            fingerprint.map(|id| (alg, hash, id))
        }
        _ => None,
    }
}

/// The (type, data) of each subpacket; None when one runs past the area.
fn subpackets(mut area: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut out = Vec::new();
    while !area.is_empty() {
        let o1 = usize::from(area[0]);
        let (len, rest) = match o1 {
            0..=191 => (o1, &area[1..]),
            192..=254 => (
                (o1 - 192) * 256 + usize::from(*area.get(1)?) + 192,
                area.get(2..)?,
            ),
            _ => (
                u32::from_be_bytes(area.get(1..5)?.try_into().ok()?) as usize,
                area.get(5..)?,
            ),
        };
        // The length counts the type byte.
        let sub = rest.get(..len)?;
        let (&ty, data) = sub.split_first()?;
        out.push((ty & 0x7f, data));
        area = &rest[len..];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::testpkg::{self, Value};
    use super::super::{FilesFrom, Format, checks, detect, read_head};

    const S_IFREG: u16 = 0o100000;
    const S_IFDIR: u16 = 0o040000;

    fn demo() -> Vec<(u32, Value)> {
        vec![
            (1000, Value::Str("demo")),
            (1001, Value::Str("1.0")),
            (1002, Value::Str("1")),
            (1022, Value::Str("x86_64")),
            (1009, Value::I32s(vec![1234])),
            (1004, Value::Str("A demo")),
            (1024, Value::Str("echo hi\n")),
            (1086, Value::Str("/bin/sh")),
            (1116, Value::I32s(vec![0, 0, 1])),
            (1117, Value::Strs(vec!["demo", "su", "demo.conf"])),
            (1118, Value::Strs(vec!["/usr/bin/", "/etc/"])),
            (
                1030,
                Value::I16s(vec![S_IFREG | 0o755, S_IFREG | 0o4755, S_IFREG | 0o644]),
            ),
            (1039, Value::Strs(vec!["root", "root", "root"])),
            (1040, Value::Strs(vec!["root", "root", "root"])),
            (1028, Value::I32s(vec![10, 20, 30])),
            (1036, Value::Strs(vec!["", "", ""])),
            (1037, Value::I32s(vec![0, 0, 1])),
            (1049, Value::Strs(vec!["libc.so.6()(64bit)", "/bin/sh"])),
        ]
    }

    /// Where the main header starts: after the lead and the padded
    /// signature header.
    fn main_at(d: &[u8]) -> usize {
        let n = u32::from_be_bytes(d[96 + 8..96 + 12].try_into().unwrap()) as usize;
        let size = u32::from_be_bytes(d[96 + 12..96 + 16].try_into().unwrap()) as usize;
        (96 + 16 + 16 * n + size).next_multiple_of(8)
    }

    #[test]
    fn an_rpm_is_detected() {
        let d = testpkg::rpm(&demo(), false);
        assert_eq!(detect(&d), Some(Format::Rpm));
    }

    #[test]
    fn rpm_summary_scripts_and_files() {
        let d = testpkg::rpm(&demo(), false);
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert_eq!(p.format, Format::Rpm);
        assert!(p.summary.contains(&("Name".into(), "demo".into())));
        assert!(p.summary.contains(&("Version".into(), "1.0".into())));
        assert!(p.summary.contains(&("Release".into(), "1".into())));
        assert!(
            p.summary
                .contains(&("Architecture".into(), "x86_64".into()))
        );
        assert!(p.summary.contains(&("Size".into(), "1234 bytes".into())));
        assert!(p.summary.contains(&("Summary".into(), "A demo".into())));
        assert_eq!(p.scripts.len(), 1);
        assert_eq!(p.scripts[0].name, "%post");
        assert_eq!(p.scripts[0].interpreter.as_deref(), Some("/bin/sh"));
        assert_eq!(p.scripts[0].body, "echo hi\n");
        assert_eq!(p.files_from, FilesFrom::RpmHeader);
        let paths: Vec<&str> = p.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/usr/bin/demo", "/usr/bin/su", "/etc/demo.conf"]);
        let su = &p.files[1];
        assert_eq!(su.mode, Some(0o104755));
        assert_eq!(su.user.as_deref(), Some("root"));
        assert_eq!(su.group.as_deref(), Some("root"));
        assert_eq!(su.size, Some(20));
        assert_eq!(su.link, None);
        assert!(!su.config);
        assert!(p.files[2].config);
        assert_eq!(
            p.relations[0],
            (
                "Requires".to_string(),
                vec!["libc.so.6()(64bit)".to_string(), "/bin/sh".to_string()]
            )
        );
        assert!(p.reading.is_empty(), "{:?}", p.reading);
        let w = checks::warnings(&p);
        assert!(
            w.iter()
                .any(|w| w.text == "setuid: /usr/bin/su" && w.strong)
        );
    }

    #[test]
    fn rpm_program_without_a_body_is_a_script() {
        let d = testpkg::rpm(
            &[
                (1000, Value::Str("demo")),
                (1086, Value::Strs(vec!["/sbin/ldconfig"])),
                (1087, Value::Strs(vec!["<lua>", "-x"])),
            ],
            false,
        );
        let p = read_head(Format::Rpm, &d, false).unwrap();
        let s: Vec<(&str, Option<&str>)> = p
            .scripts
            .iter()
            .map(|s| (s.name.as_str(), s.interpreter.as_deref()))
            .collect();
        assert_eq!(
            s,
            [("%post", Some("/sbin/ldconfig")), ("%preun", Some("<lua>"))]
        );
    }

    #[test]
    fn rpm_triggers_are_listed() {
        let mut tags = demo();
        tags.push((1066, Value::Strs(vec!["glibc", "glibc"])));
        tags.push((5069, Value::Strs(vec!["/usr/lib64"])));
        tags.push((5079, Value::Strs(vec!["/usr/share/icons"])));
        let d = testpkg::rpm(&tags, false);
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert_eq!(p.triggers, ["glibc", "/usr/lib64", "/usr/share/icons"]);
    }

    #[test]
    fn rpm_many_triggers_are_deduplicated_quickly() {
        let names: Vec<&'static str> = (0..200_000)
            .map(|i| &*Box::leak(format!("t{i}").into_boxed_str()))
            .collect();
        let mut tags = demo();
        tags.push((1066, Value::Strs(names.clone())));
        tags.push((5069, Value::Strs(names)));
        let d = testpkg::rpm(&tags, false);
        let start = std::time::Instant::now();
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        assert_eq!(p.triggers.len(), 200_000);
        assert_eq!(p.triggers[199_999], "t199999");
    }

    #[test]
    fn rpm_signature_header_cut_before_a_signature_is_not_unsigned() {
        let d = testpkg::rpm(&demo(), true);
        // Inside the signature header's index, and inside the lead.
        for cut in [96 + 10, 96 + 16, 50] {
            let p = read_head(Format::Rpm, &d[..cut], true).unwrap();
            assert_eq!(
                p.signature.as_deref(),
                Some("not read: the header goes past what was read"),
                "{cut}"
            );
        }
        // Cut where the tag shows but its data does not.
        let p = read_head(Format::Rpm, &d[..96 + 16 + 16 + 4], true).unwrap();
        assert_eq!(p.signature.as_deref(), Some("present, not read"));
        // An unsigned package cut in its signature header is not "unsigned"
        // either; a whole unsigned one is.
        let d = testpkg::rpm(&demo(), false);
        let p = read_head(Format::Rpm, &d[..96 + 20], true).unwrap();
        assert!(p.signature.is_some());
        assert!(read_head(Format::Rpm, &d[..96 + 20], false).is_err());
        let p = read_head(Format::Rpm, &d, true).unwrap();
        assert_eq!(p.signature, None);
    }

    #[test]
    fn rpm_signature_key_id_is_shown_not_verified() {
        let d = testpkg::rpm(&demo(), true);
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert_eq!(
            p.signature.as_deref(),
            Some("RSA/SHA256, key ID 0123456789abcdef, not verified")
        );
        assert!(p.summary.contains(&("Name".into(), "demo".into())));
    }

    #[test]
    fn rpm_without_signature_says_so() {
        let d = testpkg::rpm(&demo(), false);
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert_eq!(p.signature, None);
    }

    #[test]
    fn rpm_header_past_what_was_read_says_so() {
        let d = testpkg::rpm(&demo(), true);
        let at = main_at(&d);
        let n = u32::from_be_bytes(d[at + 8..at + 12].try_into().unwrap()) as usize;
        // In the middle of the data block: NAME (the first) is there, the
        // file arrays are not.
        let cut = at + 16 + 16 * n + 40;
        let p = read_head(Format::Rpm, &d[..cut], true).unwrap();
        assert!(p.reading.iter().any(|l| l.contains("V reads more")));
        assert!(p.summary.contains(&("Name".into(), "demo".into())));
        assert!(p.signature.is_some());
        // Not a problem of any one tag.
        assert_eq!(p.reading.len(), 1, "{:?}", p.reading);
        // A whole file that ends there is truncated, not cut.
        let e = read_head(Format::Rpm, &d[..cut], false).unwrap_err();
        assert!(e.contains("truncated"), "{e}");
        // A whole package read as a head is not called cut.
        let p = read_head(Format::Rpm, &d, true).unwrap();
        assert!(p.reading.is_empty(), "{:?}", p.reading);
        // Cut inside the index, and inside the signature header.
        for cut in [at + 16 + 20, 96 + 30, 50] {
            let p = read_head(Format::Rpm, &d[..cut], true).unwrap();
            assert!(p.reading.iter().any(|l| l.contains("V reads more")));
        }
    }

    #[test]
    fn rpm_index_that_lies_does_not_allocate() {
        let mut d = testpkg::rpm(&demo(), false);
        let at = main_at(&d);
        d[at + 8..at + 12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(read_head(Format::Rpm, &d, false).is_err());
        assert!(read_head(Format::Rpm, &d, true).is_err());
        let mut d = testpkg::rpm(&demo(), false);
        d[at + 12..at + 16].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(read_head(Format::Rpm, &d, false).is_err());
        // The same in the signature header.
        let mut d = testpkg::rpm(&demo(), false);
        d[96 + 8..96 + 12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(read_head(Format::Rpm, &d, false).is_err());
    }

    #[test]
    fn rpm_offsets_out_of_the_block_are_ignored() {
        let mut d = testpkg::rpm(&demo(), false);
        let at = main_at(&d);
        // The first entry (NAME): offset far out.
        d[at + 16 + 8..at + 16 + 12].copy_from_slice(&0x7fff_ffffu32.to_be_bytes());
        // The 9th (DIRINDEXES): a count that runs past the block.
        let e = at + 16 + 16 * 8;
        d[e + 12..e + 16].copy_from_slice(&u32::MAX.to_be_bytes());
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert!(!p.summary.iter().any(|(k, _)| k == "Name"));
        assert!(p.summary.contains(&("Version".into(), "1.0".into())));
        assert!(
            p.reading.iter().any(|l| l.contains("NAME")),
            "{:?}",
            p.reading
        );
        assert!(
            p.reading.iter().any(|l| l.contains("DIRINDEXES")),
            "{:?}",
            p.reading
        );
        assert!(p.files.is_empty());
    }

    #[test]
    fn rpm_unterminated_string_is_that_tags_error() {
        let mut d = testpkg::rpm(
            &[(1001, Value::Str("1.0")), (1000, Value::Str("demo"))],
            false,
        );
        // The last byte of the block is NAME's terminator.
        let at = d.len() - b"payload, never read".len() - 1;
        d[at] = b'x';
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert!(!p.summary.iter().any(|(k, _)| k == "Name"));
        assert!(p.summary.contains(&("Version".into(), "1.0".into())));
        assert!(
            p.reading.iter().any(|l| l.contains("NAME")),
            "{:?}",
            p.reading
        );
    }

    #[test]
    fn rpm_dirindexes_outside_dirnames_drop_the_list() {
        let mut tags = demo();
        tags[8] = (1116, Value::I32s(vec![0, 0, 7]));
        let d = testpkg::rpm(&tags, false);
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert!(p.files.is_empty());
        assert!(
            p.reading.iter().any(|l| l.contains("DIRINDEXES")),
            "{:?}",
            p.reading
        );
    }

    #[test]
    fn rpm_one_long_folder_shared_by_many_files_stays_bounded() {
        use super::super::limits::PATH_MAX_LEN;
        use super::super::model::names_cut;
        // One 1 MiB DIRNAME and 200 000 one-byte BASENAMES that all point at
        // it: about 2 MiB of header that once made 200 GB of paths.
        let n = 200_000;
        let dir: &'static str = Box::leak(format!("/{}/", "d".repeat(1 << 20)).into_boxed_str());
        let tags = vec![
            (1000, Value::Str("demo")),
            (1116, Value::I32s(vec![0; n])),
            (1117, Value::Strs(vec!["f"; n])),
            (1118, Value::Strs(vec![dir])),
        ];
        let d = testpkg::rpm(&tags, false);
        assert!(d.len() < 3 << 20, "{}", d.len());
        let start = std::time::Instant::now();
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        // Each path is cut, and the list stops at the names' budget.
        let path = format!("/{}…", "d".repeat(PATH_MAX_LEN - 1));
        assert_eq!(p.files[0].path, path);
        let each = path.len();
        let kept = (128 << 20) / each;
        assert_eq!(p.files.len(), kept);
        let line = format!("header: {}", names_cut(kept));
        assert!(p.reading.contains(&line), "{:?}", p.reading);
    }

    #[test]
    fn rpm_folder_and_base_are_cut_together() {
        use super::super::limits::{OWNER_MAX_LEN, PATH_MAX_LEN};
        let base: &'static str = Box::leak("b".repeat(5000).into_boxed_str());
        let owner: &'static str = Box::leak("o".repeat(1000).into_boxed_str());
        let target: &'static str = Box::leak("t".repeat(5000).into_boxed_str());
        let tags = vec![
            (1116, Value::I32s(vec![0, 0])),
            (1117, Value::Strs(vec![base, "x"])),
            (1118, Value::Strs(vec!["/usr/"])),
            (1039, Value::Strs(vec![owner, "root"])),
            (1036, Value::Strs(vec![target, ""])),
        ];
        let p = read_head(Format::Rpm, &testpkg::rpm(&tags, false), false).unwrap();
        // "/usr/" and the base, cut to the limit on the raw name.
        let want = format!("/usr/{}…", "b".repeat(PATH_MAX_LEN - 5));
        assert_eq!(p.files[0].path, want);
        assert_eq!(p.files[1].path, "/usr/x");
        assert!(p.files.iter().all(|f| !f.not_utf8));
        // Owners and link targets are cut too.
        let user = format!("{}…", "o".repeat(OWNER_MAX_LEN));
        assert_eq!(p.files[0].user.as_deref(), Some(user.as_str()));
        let link = format!("{}…", "t".repeat(PATH_MAX_LEN));
        assert_eq!(p.files[0].link.as_deref(), Some(link.as_str()));
    }

    #[test]
    fn rpm_parallel_arrays_of_other_lengths_use_the_shortest() {
        let mut tags = demo();
        tags[11] = (1030, Value::I16s(vec![S_IFDIR | 0o755, S_IFREG | 0o755]));
        let d = testpkg::rpm(&tags, false);
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert_eq!(p.files.len(), 2);
        assert_eq!(p.files[0].mode, Some(0o040755));
        assert!(
            p.reading.iter().any(|l| l.contains("lengths")),
            "{:?}",
            p.reading
        );
    }

    #[test]
    fn rpm_names_that_are_not_utf8_are_escaped() {
        let d = testpkg::rpm(
            &[
                (1116, Value::I32s(vec![0])),
                (1117, Value::Strs(vec!["a\u{80}"])),
                (1118, Value::Strs(vec!["/x/"])),
            ],
            false,
        );
        // Turn the two bytes of U+0080 into a lone 0xff.
        let mut d2 = Vec::new();
        let mut i = 0;
        while i < d.len() {
            if d[i..].starts_with(&[0xc2, 0x80]) {
                d2.extend_from_slice(&[0xff, b'b']);
                i += 2;
            } else {
                d2.push(d[i]);
                i += 1;
            }
        }
        let p = read_head(Format::Rpm, &d2, false).unwrap();
        assert_eq!(p.files[0].path, "/x/a\\xffb");
        assert!(p.files[0].not_utf8);
    }

    #[test]
    fn rpm_changelog_keeps_the_first_ten() {
        let mut tags = demo();
        let times: Vec<u32> = (0..12).map(|i| 1_700_000_000 - i * 86_400).collect();
        tags.push((1080, Value::I32s(times)));
        tags.push((1081, Value::Strs(vec!["Ann <a@x> - 1.0-1"; 12])));
        tags.push((1082, Value::Strs(vec!["- fix"; 12])));
        let d = testpkg::rpm(&tags, false);
        let p = read_head(Format::Rpm, &d, false).unwrap();
        assert_eq!(p.changelog.len(), 10);
        assert_eq!(p.changelog[0], "* Tue Nov 14 2023 Ann <a@x> - 1.0-1\n- fix");
    }

    #[test]
    fn rpm_version_6_is_named() {
        let mut d = testpkg::rpm(&demo(), false);
        d[4] = 6;
        assert_eq!(
            read_head(Format::Rpm, &d, false).unwrap_err(),
            "RPM format version 6 is not read"
        );
        d[4] = 4;
        assert!(read_head(Format::Rpm, &d, false).is_ok());
    }

    #[test]
    fn rpm_any_cut_or_flipped_byte_is_safe() {
        let d = testpkg::rpm(&demo(), true);
        for n in 0..d.len() {
            assert!(read_head(Format::Rpm, &d[..n], true).is_ok(), "{n}");
            let _ = read_head(Format::Rpm, &d[..n], false);
        }
        for i in 0..d.len() {
            for b in [0x00, 0x7f, 0xff] {
                let mut x = d.clone();
                x[i] = b;
                let _ = read_head(Format::Rpm, &x, false);
                let _ = read_head(Format::Rpm, &x, true);
            }
        }
    }

    #[test]
    fn signature_packets() {
        use super::signature_text;
        let good = testpkg::pgp_signature([1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(
            signature_text(&good),
            "RSA/SHA256, key ID 0102030405060708, not verified"
        );
        // A fingerprint instead of the issuer: its last 8 bytes.
        let mut body = vec![4, 0, 22, 10, 0, 23, 22, 33, 4];
        body.extend((0..20u8).map(|i| 0xa0 + i));
        body.extend_from_slice(&[0, 0, 0xab, 0xcd]);
        let mut p = vec![0xc2, body.len() as u8];
        p.extend_from_slice(&body);
        assert_eq!(
            signature_text(&p),
            "EdDSA/SHA512, key ID acadaeafb0b1b2b3, not verified"
        );
        // Garbage, and every cut of a good packet.
        for bad in [
            &b""[..],
            b"\x00",
            b"\xff\xff\xff\xff\xff",
            b"\x89\xff\xff\x04",
        ] {
            assert_eq!(signature_text(bad), "present, not read");
        }
        for n in 0..good.len() {
            assert_eq!(signature_text(&good[..n]), "present, not read", "{n}");
        }
    }
}
