/*! Domain values to bytes. */

use std::io;

use crate::dto::ArchiveDto;
use crate::{Archive, ArchiveError, MAX_BYTES};

/**
 * Writes an archive.
 *
 * Exercises, sessions and activities are sorted by ID, so the same data
 * gives the same bytes whatever order it arrives in.
 *
 * # Errors
 *
 * [`ArchiveError::Invalid`] for a timestamp whose year, local or in UTC,
 * has no four-digit form. Indexes in its path count in the order written,
 * not the order given. [`ArchiveError::TooLarge`] if the result would
 * exceed [`MAX_BYTES`], which [`decode`](crate::decode) would refuse.
 */
pub fn encode(archive: &Archive) -> Result<Vec<u8>, ArchiveError> {
    let document = ArchiveDto::from_domain(archive)?;
    let mut out = Capped::new(MAX_BYTES);
    /* The DTOs always serialize, so the cap is the only way to fail. */
    serde_json::to_writer_pretty(&mut out, &document).map_err(|_| ArchiveError::TooLarge)?;
    io::Write::write_all(&mut out, b"\n").map_err(|_| ArchiveError::TooLarge)?;
    Ok(out.bytes)
}

/** A buffer that fails instead of growing past a limit. */
struct Capped {
    bytes: Vec<u8>,
    limit: usize,
}

impl Capped {
    const fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
        }
    }
}

impl io::Write for Capped {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        /* `bytes` never exceeds `limit`, so this can't underflow. */
        if buf.len() > self.limit - self.bytes.len() {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.bytes.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn the_buffer_fills_to_its_limit_and_no_further() {
        let mut out = Capped::new(4);
        out.write_all(b"abc").unwrap();
        assert!(out.write_all(b"de").is_err());
        out.write_all(b"d").unwrap();
        assert!(out.write_all(b"e").is_err());
        assert_eq!(out.bytes, b"abcd");
    }
}
