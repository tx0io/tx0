//! Fixed-layout binary format for artifacts, read without deserialization.
//!
//! An artifact is a header, a list of sections and a checksum:
//!
//! ```text
//! magic     4 bytes   "TX0A"
//! kind      4 bytes   what the artifact is, for example "INDX"
//! version   u32       version of the layout of this kind
//! length    u32       of the whole artifact, checksum included
//! sections            the root list
//! checksum  32 bytes  fingerprint of everything before it
//! ```
//!
//! All integers are little-endian, and all offsets and lengths are 32 bits, so an artifact
//! is smaller than 4 GiB. A list of sections is laid out as
//!
//! ```text
//! count     u32
//! ends      [u32; count]   end of each section, counted from the first one
//! padding                  zeros up to a multiple of 8
//! sections                 each one starting at the next multiple of 8, zeros in between
//! ```
//!
//! so every section starts at a multiple of 8 within the artifact. What a section holds is
//! up to the artifact kind: raw bytes, a string, an array of `u32` or `u64`, a table of
//! fixed-size records, a pool of strings or another list of sections. Each has exactly
//! one encoding.
//!
//! [`open`] checks the header and the checksum once. Each view of a section (such as
//! [`Section::table`]) checks the shape of that section once, and from then on reads
//! straight from the input bytes, without copying and without further checks that could
//! fail. No input makes a reader panic. Because padding must be zero and every byte must
//! belong to a section, two artifacts that read the same are the same bytes.

mod read;
mod write;

use std::fmt;

pub use read::{Record, Section, Sections, Strings, Table, U32s, U64s, open};
pub use write::{RecordWriter, SectionsWriter, TableWriter};

const MAGIC: [u8; 4] = *b"TX0A";
const HEADER_LEN: usize = 16;
const CHECKSUM_LEN: usize = 32;
const CHECKSUM_DOMAIN: &str = "tx0 artifact checksum v1";

/// Sections start at multiples of this, counted from the start of the artifact.
const ALIGN: usize = 8;

/// Why bytes could not be read as an artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// Shorter than its header says, or than any artifact.
    Truncated,
    /// Does not start with the artifact magic.
    NotAnArtifact,
    /// An artifact of this other kind.
    Kind([u8; 4]),
    /// An artifact of this other version.
    Version(u32),
    /// The checksum does not match: the bytes were damaged.
    Checksum,
    /// The checksum matches, but a section does not have the shape it is read as. Either
    /// the artifact was written wrongly or it is read with the wrong layout.
    Malformed(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated => f.write_str("artifact is truncated"),
            Self::NotAnArtifact => f.write_str("not an artifact"),
            Self::Kind(kind) => write!(f, "artifact of another kind: {}", kind.escape_ascii()),
            Self::Version(version) => write!(f, "artifact of unknown version {version}"),
            Self::Checksum => f.write_str("artifact checksum does not match"),
            Self::Malformed(what) => write!(f, "malformed artifact: {what}"),
        }
    }
}

impl std::error::Error for Error {}
