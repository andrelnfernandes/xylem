//! PDFs for the tests, built in each test and never kept in the repository:
//! plain ones with `pdf-writer`, and one encrypted with a password by the
//! standard security handler of PDF 1.1 (revision 2: RC4 with a 40-bit key
//! from MD5), which hayro reads. `pdf-writer` does not encrypt, and neither
//! MD5 nor RC4 is a dependency: both are written out here, for tests only.

use pdf_writer::{Filter, Finish, Name, Rect, Ref, Str};

/// A black square of 100 points at the bottom left, and a line of text.
pub const SQUARE: &[u8] = b"0 0 0 rg 0 0 100 100 re f BT /F1 24 Tf 200 400 Td (Xylem) Tj ET";

/// The object of page `i`'s content stream (from 0) in [`pdf`].
fn content_ref(i: usize) -> Ref {
    Ref::new(11 + 2 * i as i32)
}

/// A PDF with these content streams, a page each (612 x 792 points), each
/// with Helvetica as /F1. A stream given compressed goes with /FlateDecode.
pub fn pdf(pages: &[(&[u8], bool)]) -> Vec<u8> {
    build(pages, None)
}

fn build(pages: &[(&[u8], bool)], encrypt: Option<(&[u8; 16], Ref)>) -> Vec<u8> {
    let mut pdf = pdf_writer::Pdf::new();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let font = Ref::new(3);
    let ids: Vec<(Ref, Ref)> = (0..pages.len())
        .map(|i| (Ref::new(10 + 2 * i as i32), content_ref(i)))
        .collect();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(ids.iter().map(|(page, _)| *page))
        .count(pages.len() as i32);
    for (i, ((page_id, content), (data, compressed))) in ids.iter().zip(pages).enumerate() {
        let mut page = pdf.page(*page_id);
        page.media_box(Rect::new(0.0, 0.0, 612.0, 792.0))
            .parent(tree)
            .contents(*content);
        page.resources().fonts().pair(Name(b"F1"), font);
        page.finish();
        let data = match encrypt {
            Some((key, _)) => rc4(&object_key(key, content_ref(i)), data),
            None => data.to_vec(),
        };
        let mut stream = pdf.stream(*content, &data);
        if *compressed {
            stream.filter(Filter::FlateDecode);
        }
    }
    pdf.type1_font(font).base_font(Name(b"Helvetica"));
    pdf.finish()
}

/// The 32 bytes a password is padded with.
const PAD: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

fn padded(password: &str) -> Vec<u8> {
    let mut p: Vec<u8> = password.bytes().take(32).collect();
    p.extend_from_slice(&PAD[..32 - p.len()]);
    p
}

/// The key of one object: the file's key, its number and generation.
fn object_key(file_key: &[u8; 16], id: Ref) -> Vec<u8> {
    let mut input = file_key[..5].to_vec();
    input.extend_from_slice(&id.get().to_le_bytes()[..3]);
    input.extend_from_slice(&[0, 0]);
    md5(&input)[..10].to_vec()
}

/// The PDF of [`pdf`], its streams encrypted, opened only with `user` (the
/// owner's password is another).
pub fn encrypted(pages: &[(&[u8], bool)], user: &str) -> Vec<u8> {
    const P: i32 = -4;
    let id0 = b"xylem-test-file!".to_vec();
    // Algorithm 3: O, from the owner's password.
    let owner_key = md5(&padded("owner"));
    let o = rc4(&owner_key[..5], &padded(user));
    // Algorithm 2: the key of the file.
    let mut input = padded(user);
    input.extend_from_slice(&o);
    input.extend_from_slice(&P.to_le_bytes());
    input.extend_from_slice(&id0);
    let file_key = md5(&input);
    // Algorithm 4: U.
    let u = rc4(&file_key[..5], &PAD);
    let encrypt = Ref::new(9);
    let bytes = build(pages, Some((&file_key, encrypt)));
    // The dictionary of the encryption, after the last object; the trailer
    // names it and the file's ID (offsets before it do not move).
    let mut dict = pdf_writer::Chunk::new();
    {
        let mut d = dict.indirect(encrypt).dict();
        d.pair(Name(b"Filter"), Name(b"Standard"));
        d.pair(Name(b"V"), 1);
        d.pair(Name(b"R"), 2);
        d.pair(Name(b"Length"), 40);
        d.pair(Name(b"O"), Str(&o));
        d.pair(Name(b"U"), Str(&u));
        d.pair(Name(b"P"), P);
        d.finish();
    }
    insert_object(&bytes, dict.as_bytes(), encrypt, &id0)
}

/// Puts `object` before the cross-reference table, moves the table's
/// offset, adds the object to the table, and names it and `id` in the
/// trailer.
fn insert_object(bytes: &[u8], object: &[u8], id: Ref, file_id: &[u8]) -> Vec<u8> {
    let find = |b: &[u8], what: &[u8]| memchr::memmem::rfind(b, what).unwrap();
    let xref_at = find(bytes, b"\nxref\n") + 1;
    let mut out = bytes[..xref_at].to_vec();
    let object_at = out.len();
    out.extend_from_slice(object);
    out.push(b'\n');
    let table_at = out.len();
    // The table: its first line says how many entries; one more, at the
    // object's number, and the size grows to hold it.
    let table = std::str::from_utf8(&bytes[xref_at..]).unwrap().to_string();
    let mut lines: Vec<String> = table.split('\n').map(str::to_string).collect();
    let count: usize = lines[1].split(' ').nth(1).unwrap().parse().unwrap();
    let number = id.get() as usize;
    let mut entries: Vec<String> = lines[2..2 + count].to_vec();
    while entries.len() <= number {
        entries.push("0000000000 65535 f\r".into());
    }
    entries[number] = format!("{object_at:010} 00000 n\r");
    let rest: Vec<String> = lines.split_off(2 + count);
    let size = entries.len();
    let mut table = format!("xref\n0 {size}\n");
    for e in &entries {
        table.push_str(e);
        table.push('\n');
    }
    let rest = rest.join("\n");
    // The trailer: the size, the encryption and the ID.
    let rest = rest.replacen(
        "<<",
        &format!(
            "<<\n  /Encrypt {} 0 R\n  /ID [<{}> <{}>]",
            id.get(),
            hex(file_id),
            hex(file_id)
        ),
        1,
    );
    let rest = regex::Regex::new(r"/Size \d+")
        .unwrap()
        .replace(&rest, format!("/Size {size}").as_str())
        .into_owned();
    // `startxref` points at the table, which moved.
    let rest = regex::Regex::new(r"startxref\s+\d+")
        .unwrap()
        .replace(&rest, format!("startxref\n{table_at}").as_str())
        .into_owned();
    out.extend_from_slice(table.as_bytes());
    out.extend_from_slice(rest.as_bytes());
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// RC4: the same call encrypts and decrypts.
pub fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut s: Vec<u8> = (0..=255).collect();
    let mut j = 0u8;
    for i in 0..256 {
        j = j.wrapping_add(s[i]).wrapping_add(key[i % key.len()]);
        s.swap(i, j as usize);
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|b| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(s[i as usize]);
            s.swap(i as usize, j as usize);
            b ^ s[s[i as usize].wrapping_add(s[j as usize]) as usize]
        })
        .collect()
}

/// MD5 (RFC 1321).
pub fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let k: Vec<u32> = (0..64)
        .map(|i| ((i as f64 + 1.0).sin().abs() * 4_294_967_296.0) as u32)
        .collect();
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_le_bytes());
    let mut h: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for chunk in msg.chunks(64) {
        let m: Vec<u32> = chunk
            .chunks(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let [mut a, mut b, mut c, mut d] = h;
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
    }
    let mut out = [0; 16];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
    }
    out
}

#[test]
fn md5_and_rc4_are_the_known_ones() {
    assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(
        hex(&md5(b"The quick brown fox jumps over the lazy dog")),
        "9e107d9d372bb6826bd81d3542a419d6"
    );
    // RFC 6229's first vector, key 0102030405.
    assert_eq!(hex(&rc4(&[1, 2, 3, 4, 5], &[0; 8])), "b2396305f03dc027");
}

/// A PDF of the objects given by number, written as text (the catalog is
/// object 1); the numbers missing are free. For PDFs that `pdf-writer`
/// would not write: cycles, trees too deep, names that lie.
pub fn raw(objects: &[(u32, String)]) -> Vec<u8> {
    raw_with(objects, "")
}

/// The same, with `trailer` in the trailer besides `/Size` and `/Root`.
pub fn raw_with(objects: &[(u32, String)], trailer: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let size = objects.iter().map(|(n, _)| *n).max().unwrap_or(0) + 1;
    let mut offsets = vec![None; size as usize];
    for (n, body) in objects {
        offsets[*n as usize] = Some(out.len());
        out.extend_from_slice(format!("{n} 0 obj\n{body}\nendobj\n").as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
    for at in &offsets {
        let line = match at {
            Some(at) => format!("{at:010} 00000 n\r\n"),
            None => "0000000000 65535 f\r\n".to_string(),
        };
        out.extend_from_slice(line.as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{xref}\n%%EOF\n")
            .as_bytes(),
    );
    out
}

/// A stream object of `data`.
pub fn stream(data: &str) -> String {
    format!("<< /Length {} >>\nstream\n{data}\nendstream", data.len())
}

/// Three pages of 600 x 800 points labelled i, ii and A-1, with contents
/// (One, on page 2, with Sub, on page 3; Dois, named, on page 3) and, on the
/// first page, a link at the bottom left to page 3, one to an address and
/// one to launch a program.
pub fn book() -> Vec<u8> {
    let page = |annots: &str| {
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 6 0 R {annots} >>")
    };
    raw(&[
        (
            1,
            "<< /Type /Catalog /Pages 2 0 R /Outlines 10 0 R /Names << /Dests 20 0 R >> \
             /PageLabels << /Nums [0 << /S /r >> 2 << /S /D /P (A-) >>] >> >>"
                .into(),
        ),
        (
            2,
            "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into(),
        ),
        (3, page("/Annots [7 0 R 8 0 R 9 0 R]")),
        (4, page("")),
        (5, page("")),
        (6, stream("0 0 0 rg 0 0 100 100 re f")),
        (
            7,
            "<< /Type /Annot /Subtype /Link /Rect [0 0 100 100] /Dest [5 0 R /XYZ 0 400 0] >>"
                .into(),
        ),
        (
            8,
            "<< /Type /Annot /Subtype /Link /Rect [100 700 200 800] \
             /A << /S /URI /URI (https://example.com) >> >>"
                .into(),
        ),
        (
            9,
            "<< /Type /Annot /Subtype /Link /Rect [500 700 600 800] \
             /A << /S /Launch /F (calc.exe) >> >>"
                .into(),
        ),
        (10, "<< /First 11 0 R /Last 12 0 R >>".into()),
        (
            11,
            "<< /Title (One) /Parent 10 0 R /Next 12 0 R /Dest [4 0 R /XYZ 0 800 0] \
             /First 13 0 R >>"
                .into(),
        ),
        (
            12,
            "<< /Title <FEFF0044006F00690073> /Parent 10 0 R /A << /S /GoTo /D (named) >> >>"
                .into(),
        ),
        (
            13,
            "<< /Title (Sub) /Parent 11 0 R /Dest [5 0 R /Fit] >>".into(),
        ),
        (20, "<< /Names [(named) [5 0 R /XYZ 0 200 0]] >>".into()),
    ])
}

/// A PDF of a page for each text, each drawn in Helvetica at 20 points.
pub fn texts(pages: &[&str]) -> Vec<u8> {
    let n = pages.len() as u32;
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 10 + 2 * i)).collect();
    let mut objects = vec![
        (1, "<< /Type /Catalog /Pages 2 0 R >>".to_string()),
        (
            2,
            format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")),
        ),
        (
            3,
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
        ),
    ];
    for (i, text) in pages.iter().enumerate() {
        let i = i as u32;
        objects.push((
            10 + 2 * i,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents {} 0 R \
                 /Resources << /Font << /F1 3 0 R >> >> >>",
                11 + 2 * i
            ),
        ));
        objects.push((
            11 + 2 * i,
            stream(&format!("BT /F1 20 Tf 100 700 Td ({text}) Tj ET")),
        ));
    }
    raw(&objects)
}
