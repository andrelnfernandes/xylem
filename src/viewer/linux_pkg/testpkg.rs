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

pub fn tar(items: &[Item]) -> Vec<u8> {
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

/// A tar of (name, entry type, body or link target), in that order, with
/// repeated names and links as they are given.
pub fn tar_raw(entries: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    for (name, ty, body) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(*ty);
        h.set_mode(0o644);
        if ty.is_file() {
            h.set_size(body.len() as u64);
            b.append_data(&mut h, name, *body).unwrap();
        } else {
            h.set_size(0);
            let target = std::str::from_utf8(body).unwrap();
            b.append_link(&mut h, name, target).unwrap();
        }
    }
    b.into_inner().unwrap()
}

/// A `.deb` whose control part is `control` as it is (no compression) and
/// whose data part holds `data`.
pub fn deb_raw(control: &[u8], data: &[Item]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    member(&mut out, "debian-binary", b"2.0\n");
    member(&mut out, "control.tar", control);
    member(&mut out, "data.tar", &tar(data));
    out
}

pub fn member(out: &mut Vec<u8>, name: &str, data: &[u8]) {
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

/// A value of an RPM header tag, by its type.
pub enum Value {
    Str(&'static str),
    Strs(Vec<&'static str>),
    I16s(Vec<u16>),
    I32s(Vec<u32>),
    Bin(Vec<u8>),
}

/// The key ID of the signature that `rpm(.., true)` puts in the package.
pub const RPM_KEY_ID: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];

/// An RPM header section: magic, index and data store.
pub fn rpm_header(tags: &[(u32, Value)]) -> Vec<u8> {
    let mut index = Vec::new();
    let mut store: Vec<u8> = Vec::new();
    for (tag, v) in tags {
        let align = match v {
            Value::I16s(_) => 2,
            Value::I32s(_) => 4,
            _ => 1,
        };
        while !store.len().is_multiple_of(align) {
            store.push(0);
        }
        let offset = store.len() as u32;
        let (ty, count): (u32, usize) = match v {
            Value::Str(s) => {
                store.extend_from_slice(s.as_bytes());
                store.push(0);
                (6, 1)
            }
            Value::Strs(list) => {
                for s in list {
                    store.extend_from_slice(s.as_bytes());
                    store.push(0);
                }
                (8, list.len())
            }
            Value::I16s(list) => {
                for n in list {
                    store.extend_from_slice(&n.to_be_bytes());
                }
                (3, list.len())
            }
            Value::I32s(list) => {
                for n in list {
                    store.extend_from_slice(&n.to_be_bytes());
                }
                (4, list.len())
            }
            Value::Bin(b) => {
                store.extend_from_slice(b);
                (7, b.len())
            }
        };
        for n in [*tag, ty, offset, count as u32] {
            index.extend_from_slice(&n.to_be_bytes());
        }
    }
    let mut out = vec![0x8e, 0xad, 0xe8, 0x01, 0, 0, 0, 0];
    out.extend_from_slice(&(tags.len() as u32).to_be_bytes());
    out.extend_from_slice(&(store.len() as u32).to_be_bytes());
    out.extend_from_slice(&index);
    out.extend_from_slice(&store);
    out
}

/// An OpenPGP v4 signature packet (RSA, SHA-256) with the issuer subpacket.
pub fn pgp_signature(key_id: [u8; 8]) -> Vec<u8> {
    let mut body = vec![4, 0x00, 1, 8];
    // Hashed: the creation time.
    body.extend_from_slice(&[0, 6, 5, 2, 0x65, 0, 0, 0]);
    // Unhashed: the issuer.
    body.extend_from_slice(&[0, 10, 9, 16]);
    body.extend_from_slice(&key_id);
    // Left 16 bits of the hash, then a tiny MPI.
    body.extend_from_slice(&[0xab, 0xcd, 0x00, 0x08, 0xff]);
    // Old format, tag 2, two-byte length (what rpm writes).
    let mut out = vec![0x89];
    out.extend_from_slice(&(body.len() as u16).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

/// An `.rpm`: the lead, the signature header (an RSA signature when `signed`,
/// else only a digest), the main header with `tags`, and a fake payload.
pub fn rpm(tags: &[(u32, Value)], signed: bool) -> Vec<u8> {
    let mut out = vec![0xed, 0xab, 0xee, 0xdb, 3, 0, 0, 0, 0, 1];
    let mut name = [0u8; 66];
    name[..4].copy_from_slice(b"demo");
    out.extend_from_slice(&name);
    out.extend_from_slice(&[0, 1, 0, 5]);
    out.extend_from_slice(&[0; 16]);
    let sig = if signed {
        vec![(268, Value::Bin(pgp_signature(RPM_KEY_ID)))]
    } else {
        vec![(273, Value::Str("00"))]
    };
    out.extend_from_slice(&rpm_header(&sig));
    while !out.len().is_multiple_of(8) {
        out.push(0);
    }
    out.extend_from_slice(&rpm_header(tags));
    out.extend_from_slice(b"payload, never read");
    out
}

/// An Arch package, as the viewer sees it after decompression: a tar with
/// `.PKGINFO`, then `.INSTALL` and `.MTREE` (gzip, as pacman writes it) when
/// given, then `data`.
pub fn arch(pkginfo: &str, install: Option<&str>, mtree: Option<&str>, data: &[Item]) -> Vec<u8> {
    arch_raw(pkginfo, install, mtree.map(str::as_bytes), data)
}

/// Like `arch`, with an .MTREE that need not be UTF-8.
pub fn arch_raw(
    pkginfo: &str,
    install: Option<&str>,
    mtree: Option<&[u8]>,
    data: &[Item],
) -> Vec<u8> {
    let mut meta: Vec<(&str, Vec<u8>)> = vec![(".PKGINFO", pkginfo.as_bytes().to_vec())];
    if let Some(i) = install {
        meta.push((".INSTALL", i.as_bytes().to_vec()));
    }
    if let Some(m) = mtree {
        meta.push((".MTREE", compress(m, Codec::Gzip)));
    }
    let mut items: Vec<Item> = meta
        .into_iter()
        .map(|(n, b)| Item {
            path: n,
            mode: 0o644,
            user: "root",
            link: None,
            body: Box::leak(b.into_boxed_slice()),
        })
        .collect();
    for it in data {
        items.push(Item {
            path: it.path,
            mode: it.mode,
            user: it.user,
            link: it.link,
            body: it.body,
        });
    }
    tar(&items)
}
