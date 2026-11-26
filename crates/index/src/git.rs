//! Reading the paths that git tracks, from git's own index file.
//!
//! Tracked files are part of a project even when an ignore rule matches them, so the walker
//! needs the set of tracked paths. Reading `.git/index` directly avoids starting a git
//! process and is a matter of a few milliseconds even for large repositories.
//!
//! Supported are index versions 2, 3 and 4 with SHA-1 or SHA-256 object names. Anything
//! else, or a damaged file, gives `None`, and the caller falls back to ignore rules alone.

use std::fs;
use std::path::{Path, PathBuf};

/// Paths in git's index for the work tree at `root`, sorted and without duplicates.
#[must_use]
pub fn tracked_paths(root: &Path) -> Option<Vec<String>> {
    let git_dir = git_dir(root)?;
    let hash_len = if object_format_is_sha256(&git_dir) { 32 } else { 20 };
    let mut paths = parse_index(&fs::read(git_dir.join("index")).ok()?, hash_len)?;
    paths.sort_unstable();
    paths.dedup();
    Some(paths)
}

/// The git directory of a work tree: `.git` itself, or the target of a `.git` file as used
/// by linked work trees and submodules.
fn git_dir(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git);
    }
    let text = fs::read_to_string(&dot_git).ok()?;
    let target = text.strip_prefix("gitdir:")?.trim();
    let target = Path::new(target);
    Some(if target.is_absolute() { target.to_owned() } else { root.join(target) })
}

fn object_format_is_sha256(git_dir: &Path) -> bool {
    // Linked work trees keep the configuration in the common directory.
    let common = fs::read_to_string(git_dir.join("commondir"))
        .map_or_else(|_| git_dir.to_owned(), |c| git_dir.join(c.trim()));
    fs::read_to_string(common.join("config")).is_ok_and(|config| {
        config.lines().any(|line| {
            let line: String = line.chars().filter(|c| !c.is_whitespace()).collect();
            line.eq_ignore_ascii_case("objectformat=sha256")
        })
    })
}

/// Parses the entries of an index file and returns their paths in file order.
#[must_use]
pub fn parse_index(bytes: &[u8], hash_len: usize) -> Option<Vec<String>> {
    let mut r = Reader { bytes, at: 0 };
    if r.take(4)? != b"DIRC" {
        return None;
    }
    let version = r.u32()?;
    if !(2..=4).contains(&version) {
        return None;
    }
    let count = r.u32()?;
    let mut paths: Vec<String> = Vec::with_capacity(usize::try_from(count).ok()?.min(bytes.len() / 62));
    let mut previous: Vec<u8> = Vec::new();
    for _ in 0..count {
        let start = r.at;
        // ctime, mtime, dev, ino, mode, uid, gid, size: ten 32-bit fields.
        r.take(40)?;
        r.take(hash_len)?;
        let flags = r.u16()?;
        let extended = flags & 0x4000 != 0;
        if extended {
            if version < 3 {
                return None;
            }
            r.u16()?;
        }
        let path = if version == 4 {
            let strip = r.varint()?;
            let keep = previous.len().checked_sub(usize::try_from(strip).ok()?)?;
            let suffix = r.until_nul()?;
            let mut path = previous[..keep].to_vec();
            path.extend_from_slice(suffix);
            path
        } else {
            let path = r.until_nul()?.to_vec();
            // Entries are padded with NULs to a multiple of eight bytes.
            let len = r.at - start;
            r.take((8 - len % 8) % 8)?;
            path
        };
        // Stage bits: only one entry per path matters, the dedup above removes the rest.
        paths.push(String::from_utf8(path.clone()).ok()?);
        previous = path;
    }
    Some(paths)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2)?.try_into().ok().map(u16::from_be_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_be_bytes)
    }

    fn until_nul(&mut self) -> Option<&'a [u8]> {
        let rest = self.bytes.get(self.at..)?;
        let len = rest.iter().position(|&b| b == 0)?;
        self.at += len + 1;
        Some(&rest[..len])
    }

    /// The offset encoding git uses in version 4: big-endian base-128 where every
    /// continuation adds one, so each value has exactly one encoding.
    fn varint(&mut self) -> Option<u64> {
        let mut byte = self.take(1)?[0];
        let mut value = u64::from(byte & 0x7f);
        while byte & 0x80 != 0 {
            byte = self.take(1)?[0];
            value = value.checked_add(1)?.checked_mul(128)? | u64::from(byte & 0x7f);
        }
        Some(value)
    }
}
