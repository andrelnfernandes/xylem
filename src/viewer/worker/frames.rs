//! The frames the viewer and a process apart talk in: the length of each in
//! four bytes (little endian) and then its bytes. Both sides read a frame
//! only up to a ceiling given before reading it.

use std::io::{self, Read, Write};

/// Writes one frame.
pub fn write_frame(out: &mut impl Write, body: &[u8]) -> io::Result<()> {
    let len = u32::try_from(body.len()).map_err(|_| bad("frame too long"))?;
    out.write_all(&len.to_le_bytes())?;
    out.write_all(body)?;
    out.flush()
}

/// Reads one frame of at most `max` bytes; `None` at the end of the input
/// before a frame starts.
pub fn read_frame(input: &mut impl Read, max: u32) -> io::Result<Option<Vec<u8>>> {
    read_frame_within(input, || max)
}

/// The same, with the ceiling asked for once the length has come: a thread
/// that waits for answers learns the ceiling of the request sent meanwhile.
pub fn read_frame_within(
    input: &mut impl Read,
    max: impl FnOnce() -> u32,
) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0; 4];
    let mut got = 0;
    while got < 4 {
        match input.read(&mut len[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let len = u32::from_le_bytes(len);
    if len > max() {
        return Err(bad("frame over its ceiling"));
    }
    let mut body = vec![0; len as usize];
    input.read_exact(&mut body)?;
    Ok(Some(body))
}

fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_keep_to_their_ceiling() {
        let mut out = Vec::new();
        write_frame(&mut out, b"hello").unwrap();
        write_frame(&mut out, b"").unwrap();
        let mut input = &out[..];
        assert_eq!(read_frame(&mut input, 5).unwrap().unwrap(), b"hello");
        assert_eq!(read_frame(&mut input, 5).unwrap().unwrap(), b"");
        assert_eq!(read_frame(&mut input, 5).unwrap(), None);
        // Over the ceiling: refused before anything is allocated.
        let mut input = &[0xff, 0xff, 0xff, 0x7f][..];
        assert!(read_frame(&mut input, 1 << 20).is_err());
        // Cut in the length and in the body.
        assert!(read_frame(&mut &[1, 0][..], 9).is_err());
        assert!(read_frame(&mut &[3, 0, 0, 0, 1][..], 9).is_err());
    }
}
