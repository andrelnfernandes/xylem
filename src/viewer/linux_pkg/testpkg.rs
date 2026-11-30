//! Builds packages for the tests.

use std::io::Write;

use super::decode::Codec;

pub struct Item {
    pub path: &'static str,
    pub mode: u32,
    pub user: &'static str,
    pub link: Option<&'static str>,
    pub body: &'static [u8],
}

pub fn compress(bytes: &[u8], codec: Codec) -> Vec<u8> {
    match codec {
        Codec::None => bytes.to_vec(),
        Codec::Gzip => {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            e.write_all(bytes).unwrap();
            e.finish().unwrap()
        }
        Codec::Xz => {
            let mut e =
                lzma_rust2::XzWriter::new(Vec::new(), lzma_rust2::XzOptions::with_preset(1))
                    .unwrap();
            e.write_all(bytes).unwrap();
            e.finish().unwrap()
        }
        Codec::Zstd => {
            ruzstd::encoding::compress_to_vec(bytes, ruzstd::encoding::CompressionLevel::Fastest)
        }
        Codec::Bzip2 => {
            let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::fast());
            e.write_all(bytes).unwrap();
            e.finish().unwrap()
        }
        Codec::Lzma => panic!("no .lzma encoder for the tests"),
    }
}

fn suffix(codec: Codec) -> &'static str {
    match codec {
        Codec::None => "",
        Codec::Gzip => ".gz",
        Codec::Xz => ".xz",
        Codec::Zstd => ".zst",
        Codec::Bzip2 => ".bz2",
        Codec::Lzma => ".lzma",
    }
}

fn tar(items: &[Item]) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    for it in items {
        let mut h = tar::Header::new_gnu();
        h.set_mode(it.mode);
        h.set_username(it.user).unwrap();
        h.set_groupname(it.user).unwrap();
        h.set_mtime(0);
        match it.link {
            Some(target) => {
                h.set_entry_type(tar::EntryType::Symlink);
                h.set_size(0);
                b.append_link(&mut h, it.path, target).unwrap();
            }
            None => {
                h.set_entry_type(tar::EntryType::Regular);
                h.set_size(it.body.len() as u64);
                b.append_data(&mut h, it.path, it.body).unwrap();
            }
        }
    }
    b.into_inner().unwrap()
}

fn member(out: &mut Vec<u8>, name: &str, data: &[u8]) {
    out.extend_from_slice(
        format!(
            "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            0,
            0,
            0,
            100644,
            data.len()
        )
        .as_bytes(),
    );
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(b'\n');
    }
}

/// A `.deb`: `control` holds (file name, content) pairs of the control part.
pub fn deb(
    control: &[(&str, &[u8])],
    data: &[Item],
    control_codec: Codec,
    data_codec: Codec,
) -> Vec<u8> {
    let ctl: Vec<Item> = control
        .iter()
        .map(|(n, b)| Item {
            path: Box::leak(format!("./{n}").into_boxed_str()),
            mode: 0o644,
            user: "root",
            link: None,
            body: Box::leak(b.to_vec().into_boxed_slice()),
        })
        .collect();
    let mut out = b"!<arch>\n".to_vec();
    member(&mut out, "debian-binary", b"2.0\n");
    let name = format!("control.tar{}", suffix(control_codec));
    member(&mut out, &name, &compress(&tar(&ctl), control_codec));
    let name = format!("data.tar{}", suffix(data_codec));
    member(&mut out, &name, &compress(&tar(data), data_codec));
    out
}
