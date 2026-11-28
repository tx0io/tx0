//! Archives: the objects of a store in one file, to carry a cache to another machine.
//!
//! An archive is read as untrusted input. Its structure is checked as it is read: every
//! length is bounded before anything is allocated for it, a record that does not fit is an
//! error, and a checksum over the whole file, at its end, must match. Nothing in an archive
//! is ever interpreted beyond its framing; objects are bytes under a name, as in the store.
//!
//! ```text
//! header   "TX0A"  format: u32  label length: u16  label: [u8; length]
//! object   1: u8   name: [u8; 32]  length: u32  payload: [u8; length]
//! end      0: u8   objects: u64  checksum: [u8; 32]
//! ```
//!
//! Integers are little-endian. The label names what made the archive, such as the version
//! of the tool, so that an archive of another version can be refused before it is read on.
//! The checksum is a fingerprint of every byte before it.

use std::io::{self, BufRead, ErrorKind, Write};

use tx0_fingerprint::{Fingerprint, StableHasher};

const MAGIC: &[u8; 4] = b"TX0A";
const FORMAT: u32 = 1;
const DOMAIN: &str = "tx0 cache archive v1";
const OBJECT: u8 = 1;
const END: u8 = 0;

/// The largest object an archive holds. Larger objects are left out of an archive: they are
/// cached results, and leaving one out costs a miss.
pub const MAX_ARCHIVED: usize = 256 << 20;

/// The longest label.
pub const MAX_LABEL: usize = 1024;

/// Writes an archive, object by object.
pub struct ArchiveWriter<W: Write> {
    out: W,
    hasher: StableHasher,
    objects: u64,
    bytes: u64,
}

impl<W: Write> ArchiveWriter<W> {
    /// Starts an archive with its header.
    ///
    /// # Errors
    ///
    /// On errors of `out`, and for a label longer than [`MAX_LABEL`].
    pub fn new(out: W, label: &str) -> io::Result<Self> {
        let len = u16::try_from(label.len())
            .ok()
            .filter(|&len| usize::from(len) <= MAX_LABEL)
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "the label of an archive is too long"))?;
        let mut writer = Self { out, hasher: StableHasher::new(DOMAIN), objects: 0, bytes: 0 };
        writer.put(MAGIC)?;
        writer.put(&FORMAT.to_le_bytes())?;
        writer.put(&len.to_le_bytes())?;
        writer.put(label.as_bytes())?;
        Ok(writer)
    }

    /// Adds an object, and returns whether it was added: objects larger than
    /// [`MAX_ARCHIVED`] are left out.
    ///
    /// # Errors
    ///
    /// On errors of the output.
    pub fn add(&mut self, name: Fingerprint, payload: &[u8]) -> io::Result<bool> {
        let Some(len) = u32::try_from(payload.len()).ok().filter(|_| payload.len() <= MAX_ARCHIVED) else {
            return Ok(false);
        };
        self.put(&[OBJECT])?;
        self.put(name.as_bytes())?;
        self.put(&len.to_le_bytes())?;
        self.put(payload)?;
        self.objects += 1;
        self.bytes += payload.len() as u64;
        Ok(true)
    }

    /// Ends the archive and gives back the output with what was written.
    ///
    /// # Errors
    ///
    /// On errors of the output.
    pub fn finish(mut self) -> io::Result<(W, Summary)> {
        self.put(&[END])?;
        self.put(&self.objects.to_le_bytes())?;
        let checksum = self.hasher.finish();
        self.out.write_all(checksum.as_bytes())?;
        self.out.flush()?;
        Ok((self.out, Summary { objects: self.objects, bytes: self.bytes }))
    }

    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.hasher.write_raw(bytes);
        self.out.write_all(bytes)
    }
}

impl<W: Write> std::fmt::Debug for ArchiveWriter<W> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArchiveWriter")
            .field("objects", &self.objects)
            .field("bytes", &self.bytes)
            .finish_non_exhaustive()
    }
}

/// What an archive holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub objects: u64,
    /// Bytes of the objects, without the framing.
    pub bytes: u64,
}

/// Reads an archive and hands each object to `f`, after `accept` has seen its label and
/// not refused it. The whole input is read and checked; an input that is not a whole,
/// undamaged archive is an error with [`ErrorKind::InvalidData`], which may come after `f`
/// has seen objects. To act only on archives that are whole, read an archive once with an
/// `f` that does nothing, then again.
///
/// # Errors
///
/// On errors of the input, of `accept` and of `f`, and for an input that is not an archive.
pub fn read_archive(
    input: impl BufRead,
    accept: impl FnOnce(&str) -> io::Result<()>,
    mut f: impl FnMut(Fingerprint, &[u8]) -> io::Result<()>,
) -> io::Result<Summary> {
    let mut r = Reader { input, hasher: StableHasher::new(DOMAIN) };
    if &r.array::<4>()? != MAGIC {
        return Err(invalid("not a tx0 cache archive"));
    }
    let format = u32::from_le_bytes(r.array()?);
    if format != FORMAT {
        return Err(invalid(&format!("archive format {format} is not known to this version")));
    }
    let label_len = usize::from(u16::from_le_bytes(r.array()?));
    if label_len > MAX_LABEL {
        return Err(invalid("the label of the archive is too long"));
    }
    let mut label = vec![0; label_len];
    r.fill(&mut label)?;
    accept(std::str::from_utf8(&label).map_err(|_| invalid("the label of the archive is not text"))?)?;
    let mut summary = Summary::default();
    let mut payload = Vec::new();
    loop {
        match r.array::<1>()?[0] {
            OBJECT => {
                let name = Fingerprint::from_bytes(r.array()?);
                let len = u32::from_le_bytes(r.array()?) as usize;
                if len > MAX_ARCHIVED {
                    return Err(invalid("an object of the archive is too large"));
                }
                payload.clear();
                payload.resize(len, 0);
                r.fill(&mut payload)?;
                f(name, &payload)?;
                summary.objects += 1;
                summary.bytes += len as u64;
                if payload.capacity() > 16 << 20 {
                    payload = Vec::new();
                }
            }
            END => break,
            _ => return Err(invalid("the archive is damaged")),
        }
    }
    let count = u64::from_le_bytes(r.array()?);
    let expected = r.hasher.finish();
    let mut checksum = [0; 32];
    r.input.read_exact(&mut checksum).map_err(eof)?;
    if count != summary.objects || checksum != *expected.as_bytes() {
        return Err(invalid("the archive is damaged"));
    }
    if !r.input.fill_buf()?.is_empty() {
        return Err(invalid("the archive goes on after its end"));
    }
    Ok(summary)
}

struct Reader<R> {
    input: R,
    hasher: StableHasher,
}

impl<R: BufRead> Reader<R> {
    fn fill(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.input.read_exact(buf).map_err(eof)?;
        self.hasher.write_raw(buf);
        Ok(())
    }

    fn array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut out = [0; N];
        self.fill(&mut out)?;
        Ok(out)
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message.to_owned())
}

fn eof(error: io::Error) -> io::Error {
    if error.kind() == ErrorKind::UnexpectedEof { invalid("the archive ends too early") } else { error }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(n: u8) -> Fingerprint {
        Fingerprint::from_bytes([n; 32])
    }

    fn archive(objects: &[(Fingerprint, Vec<u8>)]) -> Vec<u8> {
        let mut writer = ArchiveWriter::new(Vec::new(), "tx0 1.2.3").unwrap();
        for (name, payload) in objects {
            assert!(writer.add(*name, payload).unwrap());
        }
        writer.finish().unwrap().0
    }

    type Objects = Vec<(Fingerprint, Vec<u8>)>;

    fn read_all(bytes: &[u8]) -> io::Result<(String, Objects)> {
        let mut label = String::new();
        let mut found = Vec::new();
        read_archive(
            bytes,
            |l| {
                label = l.to_owned();
                Ok(())
            },
            |name, payload| {
                found.push((name, payload.to_vec()));
                Ok(())
            },
        )?;
        Ok((label, found))
    }

    #[test]
    fn objects_come_back_as_written() {
        let objects = vec![(name(1), b"one".to_vec()), (name(2), Vec::new()), (name(3), vec![7; 100_000])];
        let bytes = archive(&objects);
        let (label, found) = read_all(&bytes).unwrap();
        assert_eq!(label, "tx0 1.2.3");
        assert_eq!(found, objects);
    }

    #[test]
    fn every_truncation_and_every_flipped_byte_is_refused() {
        let bytes = archive(&[(name(1), b"payload".to_vec()), (name(2), b"more".to_vec())]);
        for end in 0..bytes.len() {
            let error = read_all(&bytes[..end]).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidData, "truncated at {end}");
        }
        for at in 0..bytes.len() {
            let mut damaged = bytes.clone();
            damaged[at] ^= 0x40;
            assert!(read_all(&damaged).is_err(), "flipped byte {at}");
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(read_all(&longer).is_err());
    }

    #[test]
    fn a_huge_length_is_refused_before_anything_is_allocated() {
        let mut bytes = archive(&[]);
        // Replace the end marker with an object that claims 4 GiB.
        let at = bytes.len() - 1 - 8 - 32;
        bytes.truncate(at);
        bytes.push(OBJECT);
        bytes.extend_from_slice(&[0; 32]);
        bytes.extend_from_slice(&u32::MAX.to_le_bytes());
        let error = read_all(&bytes).unwrap_err();
        assert!(error.to_string().contains("too large"), "{error}");
    }

    #[test]
    fn the_label_can_refuse_the_archive() {
        let bytes = archive(&[(name(1), b"x".to_vec())]);
        let mut seen = 0;
        let refused = read_archive(
            &bytes[..],
            |_| Err(io::Error::other("another version")),
            |_, _| {
                seen += 1;
                Ok(())
            },
        );
        assert!(refused.is_err());
        assert_eq!(seen, 0);
    }

    #[test]
    fn large_objects_are_left_out() {
        let mut writer = ArchiveWriter::new(Vec::new(), "").unwrap();
        assert!(!writer.add(name(1), &vec![0; MAX_ARCHIVED + 1]).unwrap());
        let (bytes, summary) = writer.finish().unwrap();
        assert_eq!(summary, Summary::default());
        assert_eq!(read_all(&bytes).unwrap().1, Vec::new());
    }
}
