//! Content-addressed store for immutable artifacts.
//!
//! An object is a sequence of bytes stored under a fingerprint, usually the fingerprint of the
//! bytes themselves ([`Store::name_of`]). Objects never change, and every read is verified, so
//! damage on disk shows up as an error or a miss, never as wrong bytes.
//!
//! There are two layouts:
//!
//! - [`Store`] keeps one file per object. It needs no coordination between writers and suits
//!   shared directories.
//! - [`SegmentStore`] packs objects into append-only segment files that any number of
//!   processes write at once, each to a segment of its own, with sorted, memory-mapped index
//!   files; [`SegmentReader`] reads stores it cannot write. It is the local cache: compact on
//!   disk, opened in the same time at any size, and kept within a size budget by a collection
//!   that retains what was read.
//!
//! An [archive](read_archive) holds the objects of a store in one file, to carry a cache
//! to another machine; it is checked as untrusted input when it is read.

mod archive;
mod cache;
mod directory;
pub mod overlay;
mod segments;
pub mod table;

pub use archive::{ArchiveWriter, MAX_ARCHIVED, MAX_LABEL, Summary, read_archive};
pub use cache::Cache;
pub use directory::Store;
pub use overlay::{Delta, InOrder, Overlay};
pub use segments::{Collected, Config, SegmentReader, SegmentStore, Stats};
pub use table::{Table, TableBuilder, TableError};
