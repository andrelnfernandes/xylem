//! The data inspector of the hex mode (`I`): the bytes at the cursor read
//! as the numbers and the dates a file keeps in them, in the two byte
//! orders (docs/plans/swiss-knife.md, idea 6).
//!
//! Nothing here trusts the bytes: each value is a fixed number of them
//! read as it is, a value that is no date says so, and what is shown is
//! digits and the letters of this file, never a byte of the file itself
//! but one printable ASCII character.

use chrono::{DateTime, Datelike};

/// The most bytes a value takes.
pub const BYTES: usize = 8;

/// What stands for a value the bytes left do not reach, or that is none.
const NONE: &str = "—";

/// A row of the inspector: what the bytes are read as, then the value in
/// little-endian and in big-endian order (empty when the order makes no
/// difference).
pub type Row = (&'static str, String, String);

/// The bytes at the cursor, in the two orders: `N` of them, if they are
/// there.
fn both<const N: usize>(bytes: &[u8]) -> Option<([u8; N], [u8; N])> {
    let le: [u8; N] = bytes.get(..N)?.try_into().ok()?;
    let mut be = le;
    be.reverse();
    Some((le, be))
}

/// A value and, when its sign bit is set, what it is as a signed one.
fn with_signed(unsigned: u64, signed: i64) -> String {
    if signed < 0 {
        format!("{unsigned}  ({signed})")
    } else {
        unsigned.to_string()
    }
}

/// A floating point number in few characters: as it is written when it is
/// of a size to read, with an exponent otherwise.
fn float(v: f64, digits: usize) -> String {
    let a = v.abs();
    if v.is_nan() {
        "NaN".into()
    } else if v.is_infinite() {
        if v > 0.0 { "+infinity" } else { "-infinity" }.into()
    } else if a == 0.0 || (1e-5..1e15).contains(&a) {
        let text = format!("{v:.digits$}");
        let text = text.trim_end_matches('0').trim_end_matches('.');
        if text.is_empty() || text == "-" {
            "0".into()
        } else {
            text.to_string()
        }
    } else {
        format!("{v:.digits$e}")
    }
}

/// The moment `seconds` after 1970, in UTC, when it is in a year a file
/// could mean (1601, where the dates of Windows start, to 9999).
fn date(seconds: i64) -> Option<String> {
    let t = DateTime::from_timestamp(seconds, 0)?;
    (1601..=9999)
        .contains(&t.year())
        .then(|| t.format("%Y-%m-%d %H:%M:%S UTC").to_string())
}

/// A 64-bit Unix time: in seconds, or in milliseconds when the seconds are
/// no date.
fn time64(v: i64) -> String {
    date(v)
        .or_else(|| date(v.div_euclid(1000)).map(|d| format!("{d} (ms)")))
        .unwrap_or_else(|| NONE.into())
}

/// A FILETIME of Windows: periods of 100 ns since 1601.
fn filetime(v: u64) -> String {
    i64::try_from(v / 10_000_000)
        .ok()
        .and_then(|s| date(s - 11_644_473_600))
        .unwrap_or_else(|| NONE.into())
}

/// The rows of the inspector for `bytes`, those at the cursor and after it
/// (up to [`BYTES`] are read).
pub fn rows(bytes: &[u8]) -> Vec<Row> {
    let none = || (NONE.to_string(), NONE.to_string());
    let pair = |le: Option<(String, String)>| le.unwrap_or_else(none);
    let mut out: Vec<Row> = Vec::new();
    let byte = bytes.first().map_or(NONE.to_string(), |&b| {
        let shown = if b.is_ascii_graphic() || b == b' ' {
            format!("  '{}'", b as char)
        } else {
            String::new()
        };
        format!(
            "{}  0x{b:02X}  0b{b:08b}{shown}",
            with_signed(u64::from(b), i64::from(b as i8))
        )
    });
    out.push(("8 bits", byte, String::new()));
    let (le, be) = pair(both::<2>(bytes).map(|(le, be)| {
        let of = |b| {
            with_signed(
                u64::from(u16::from_le_bytes(b)),
                i64::from(i16::from_le_bytes(b)),
            )
        };
        (of(le), of(be))
    }));
    out.push(("16 bits", le, be));
    let (le, be) = pair(both::<4>(bytes).map(|(le, be)| {
        let of = |b| {
            with_signed(
                u64::from(u32::from_le_bytes(b)),
                i64::from(i32::from_le_bytes(b)),
            )
        };
        (of(le), of(be))
    }));
    out.push(("32 bits", le, be));
    let wide = both::<8>(bytes);
    let (le, be) = pair(wide.map(|(le, be)| {
        (
            u64::from_le_bytes(le).to_string(),
            u64::from_le_bytes(be).to_string(),
        )
    }));
    out.push(("64 bits", le, be));
    let (le, be) = pair(wide.map(|(le, be)| {
        (
            i64::from_le_bytes(le).to_string(),
            i64::from_le_bytes(be).to_string(),
        )
    }));
    out.push(("64 signed", le, be));
    let (le, be) = pair(both::<4>(bytes).map(|(le, be)| {
        let of = |b| float(f64::from(f32::from_le_bytes(b)), 7);
        (of(le), of(be))
    }));
    out.push(("Float 32", le, be));
    let (le, be) = pair(wide.map(|(le, be)| {
        let of = |b| float(f64::from_le_bytes(b), 15);
        (of(le), of(be))
    }));
    out.push(("Float 64", le, be));
    let (le, be) = pair(both::<4>(bytes).map(|(le, be)| {
        let of = |b| date(i64::from(u32::from_le_bytes(b))).unwrap_or_else(|| NONE.into());
        (of(le), of(be))
    }));
    out.push(("Unix time 32", le, be));
    let (le, be) = pair(wide.map(|(le, be)| {
        (
            time64(i64::from_le_bytes(le)),
            time64(i64::from_le_bytes(be)),
        )
    }));
    out.push(("Unix time 64", le, be));
    let (le, be) = pair(wide.map(|(le, be)| {
        (
            filetime(u64::from_le_bytes(le)),
            filetime(u64::from_le_bytes(be)),
        )
    }));
    out.push(("FILETIME", le, be));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(bytes: &[u8], label: &str) -> (String, String) {
        let (_, le, be) = rows(bytes)
            .into_iter()
            .find(|r| r.0 == label)
            .expect("the row");
        (le, be)
    }

    #[test]
    fn integers_are_read_in_the_two_orders_and_signed_when_negative() {
        let b = [0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x88];
        assert_eq!(row(&b, "8 bits").0, "1  0x01  0b00000001");
        assert_eq!(row(&b, "16 bits"), ("513".into(), "258".into()));
        assert_eq!(row(&b, "32 bits"), ("67305985".into(), "16909060".into()));
        assert_eq!(
            row(&b, "64 bits"),
            ("9801809732607083009".into(), "72623859790382984".into())
        );
        assert_eq!(
            row(&b, "64 signed"),
            ("-8644934341102468607".into(), "72623859790382984".into())
        );
        let b = [0xFF, 0xFE, 0xFF, 0xFF];
        assert_eq!(row(&b, "8 bits").0, "255  (-1)  0xFF  0b11111111");
        assert_eq!(
            row(&b, "16 bits"),
            ("65279  (-257)".into(), "65534  (-2)".into())
        );
        assert_eq!(
            row(&b, "32 bits"),
            ("4294967039  (-257)".into(), "4294901759  (-65537)".into())
        );
        assert_eq!(row(b"A", "8 bits").0, "65  0x41  0b01000001  'A'");
    }

    #[test]
    fn what_the_bytes_left_do_not_reach_is_no_value() {
        let none = |b: &[u8], label: &str| row(b, label) == (NONE.to_string(), NONE.to_string());
        assert_eq!(row(&[], "8 bits").0, NONE);
        assert!(none(&[1], "16 bits"));
        assert!(none(&[1, 2, 3], "32 bits") && none(&[1, 2, 3], "Float 32"));
        assert!(!none(&[1, 2, 3, 4], "32 bits") && !none(&[1, 2, 3, 4], "Unix time 32"));
        for label in [
            "64 bits",
            "64 signed",
            "Float 64",
            "Unix time 64",
            "FILETIME",
        ] {
            assert!(none(&[1, 2, 3, 4, 5, 6, 7], label), "{label}");
        }
        assert_eq!(rows(&[0; 64]), rows(&[0; 8]), "only eight are read");
        assert_eq!(rows(&[]).len(), 10);
    }

    #[test]
    fn floats_are_short_and_say_what_is_no_number() {
        let f32le = |v: f32| row(&v.to_le_bytes(), "Float 32").0;
        assert_eq!(f32le(1.5), "1.5");
        assert_eq!(f32le(0.0), "0");
        assert_eq!(f32le(-2.0), "-2");
        assert_eq!(f32le(f32::NAN), "NaN");
        assert_eq!(f32le(f32::INFINITY), "+infinity");
        assert_eq!(f32le(1e30), "1.0000000e30");
        let f64be = |v: f64| row(&v.to_be_bytes(), "Float 64").1;
        assert_eq!(f64be(std::f64::consts::PI), "3.141592653589793");
        assert_eq!(f64be(f64::NEG_INFINITY), "-infinity");
        assert_eq!(f64be(1e-300), "1.000000000000000e-300");
        // Never longer than a column of the inspector.
        for v in [f64::MAX, f64::MIN_POSITIVE, -f64::MAX, 123456789012345.6] {
            assert!(f64be(v).len() <= 24, "{}", f64be(v));
        }
    }

    #[test]
    fn dates_are_utc_and_only_those_a_file_could_mean() {
        let secs: u32 = 1_797_718_265;
        let mut b = secs.to_le_bytes().to_vec();
        b.extend([0; 4]);
        assert_eq!(row(&b, "Unix time 32").0, "2026-12-19 22:11:05 UTC");
        assert_eq!(row(&b, "Unix time 64").0, "2026-12-19 22:11:05 UTC");
        assert_eq!(
            row(&secs.to_be_bytes(), "Unix time 32").1,
            "2026-12-19 22:11:05 UTC"
        );
        assert_eq!(row(&[0; 4], "Unix time 32").0, "1970-01-01 00:00:00 UTC");
        // Milliseconds, when the seconds are no date.
        let ms = (i64::from(secs) * 1000 + 250).to_le_bytes();
        assert_eq!(row(&ms, "Unix time 64").0, "2026-12-19 22:11:05 UTC (ms)");
        assert_eq!(row(&i64::MAX.to_le_bytes(), "Unix time 64").0, NONE);
        assert_eq!(row(&i64::MIN.to_le_bytes(), "Unix time 64").0, NONE);
        // The FILETIME of the same moment, and one that is none.
        let ft = (u64::from(secs) + 11_644_473_600) * 10_000_000;
        assert_eq!(
            row(&ft.to_le_bytes(), "FILETIME").0,
            "2026-12-19 22:11:05 UTC"
        );
        assert_eq!(row(&[0; 8], "FILETIME").0, "1601-01-01 00:00:00 UTC");
        assert_eq!(row(&[0xFF; 8], "FILETIME").0, NONE);
    }

    #[test]
    fn any_bytes_give_ten_rows_of_printable_text() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        for n in 0..2000 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let bytes = seed.to_le_bytes();
            let rows = rows(&bytes[..n % 9]);
            assert_eq!(rows.len(), 10);
            for (_, le, be) in rows {
                for text in [le, be] {
                    assert!(text.chars().count() <= 30, "{text}");
                    assert!(text.chars().all(|c| !c.is_control()), "{text:?}");
                }
            }
        }
    }
}
