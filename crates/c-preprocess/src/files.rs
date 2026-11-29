//! Source files of a session: reading, identity and positions.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};

use tx0_fingerprint::Fingerprint;

use crate::intern::{FxMap, Sym};
use crate::text;
use crate::token::{ENTRY_BASE, Loc, small};

/// The largest header that is read, as the largest file that is checked: a larger one is
/// as if it were not there, and the inclusion fails.
pub(crate) const MAX_HEADER_BYTES: u64 = 32 << 20;

/// A file of a session, by identity: two paths that name the same file give the same id.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct FileId(pub(crate) u32);

#[derive(Debug)]
pub(crate) struct SourceFile {
    /// The path the file was first opened by, or the name of a file made in memory.
    pub(crate) path: PathBuf,
    pub(crate) text: Arc<[u8]>,
    /// The location of its first byte.
    pub(crate) base: u32,
    pub(crate) fingerprint: Fingerprint,
    lines: OnceLock<Vec<u32>>,
    /// The macro that guards the whole file, once a full reading has shown one.
    pub(crate) guard: Option<Sym>,
    /// Set once a full reading has shown that no macro guards the file.
    pub(crate) unguarded: bool,
    trigraphs: OnceLock<Vec<u32>>,
    replaced: OnceLock<Arc<[u8]>>,
}

impl SourceFile {
    /// Byte offsets where lines start.
    pub(crate) fn lines(&self) -> &[u32] {
        self.lines.get_or_init(|| {
            let mut starts = vec![0];
            for (i, &b) in self.text.iter().enumerate() {
                if b == b'\n' || b == b'\r' && self.text.get(i + 1) != Some(&b'\n') {
                    starts.push(small(i) + 1);
                }
            }
            starts
        })
    }

    /// The offsets of the trigraphs in the text.
    pub(crate) fn trigraphs(&self) -> &[u32] {
        self.trigraphs.get_or_init(|| text::trigraphs(&self.text))
    }

    /// The text with trigraphs replaced, at the same length.
    pub(crate) fn replaced_text(&self) -> Arc<[u8]> {
        self.replaced.get_or_init(|| text::replace_trigraphs(&self.text, self.trigraphs())).clone()
    }

    /// The line, from 1, and column, from 1 in bytes, of `offset`.
    pub(crate) fn line_column(&self, offset: u32) -> (u32, u32) {
        let lines = self.lines();
        let line = lines.partition_point(|&start| start <= offset);
        let start = lines[line - 1];
        (small(line), offset - start + 1)
    }
}

/// The files of a session, the file system and files given in memory.
#[derive(Debug, Default)]
pub(crate) struct Files {
    pub(crate) all: Vec<SourceFile>,
    /// Files by identity: the canonical path, or the normalized path of a file in memory.
    by_identity: BTreeMap<PathBuf, FileId>,
    /// Results of opening a path as written, so that each path is looked up once.
    opened: FxMap<PathBuf, Option<FileId>>,
    /// Files given in memory, which take precedence over the file system.
    overlay: BTreeMap<PathBuf, Arc<[u8]>>,
    /// Files made from text, such as predefined macros, by name and fingerprint.
    made: BTreeMap<(String, Fingerprint), FileId>,
    next_base: u32,
    /// Bytes read from the file system.
    pub(crate) bytes_read: u64,
}

/// Removes `.` and resolves `..` lexically.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

impl Files {
    pub(crate) fn get(&self, id: FileId) -> &SourceFile {
        &self.all[id.0 as usize]
    }

    pub(crate) fn get_mut(&mut self, id: FileId) -> &mut SourceFile {
        &mut self.all[id.0 as usize]
    }

    pub(crate) fn add_overlay(&mut self, path: &Path, text: Arc<[u8]>) {
        self.overlay.insert(normalize(path), text);
        self.opened.clear();
    }

    fn add(&mut self, identity: PathBuf, path: PathBuf, text: Arc<[u8]>) -> Option<FileId> {
        let size = u32::try_from(text.len()).ok()?;
        let end = self.next_base.checked_add(size)?.checked_add(1)?;
        if end >= ENTRY_BASE {
            return None;
        }
        let id = FileId(u32::try_from(self.all.len()).ok()?);
        let fingerprint = Fingerprint::of_bytes("tx0 c source v1", &text);
        self.all.push(SourceFile {
            path,
            text,
            base: self.next_base,
            fingerprint,
            lines: OnceLock::new(),
            guard: None,
            unguarded: false,
            trigraphs: OnceLock::new(),
            replaced: OnceLock::new(),
        });
        self.next_base = end;
        self.by_identity.insert(identity, id);
        Some(id)
    }

    /// Opens the file at `path`, from memory or from the file system.
    pub(crate) fn open(&mut self, path: &Path) -> Option<FileId> {
        if let Some(&known) = self.opened.get(path) {
            return known;
        }
        let found = self.open_uncached(path);
        self.opened.insert(path.to_path_buf(), found);
        found
    }

    fn open_uncached(&mut self, path: &Path) -> Option<FileId> {
        let normal = normalize(path);
        if let Some(text) = self.overlay.get(&normal).cloned() {
            if let Some(&id) = self.by_identity.get(&normal) {
                return Some(id);
            }
            return self.add(normal, path.to_path_buf(), text);
        }
        if crate::builtin::is_builtin(&normal) {
            if let Some(&id) = self.by_identity.get(&normal) {
                return Some(id);
            }
            let text = crate::builtin::header(&normal)?;
            return self.add(normal, path.to_path_buf(), text);
        }
        let identity = fs::canonicalize(path).ok()?;
        if let Some(&id) = self.by_identity.get(&identity) {
            return Some(id);
        }
        let metadata = fs::metadata(&identity).ok()?;
        if !metadata.is_file() || metadata.len() > MAX_HEADER_BYTES {
            return None;
        }
        let mut bytes = Vec::new();
        fs::File::open(&identity).ok()?.take(MAX_HEADER_BYTES + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > MAX_HEADER_BYTES {
            return None;
        }
        let text: Arc<[u8]> = bytes.into();
        self.bytes_read += text.len() as u64;
        self.add(identity, path.to_path_buf(), text)
    }

    /// A file made from `text`, such as the predefined macros. Equal names and texts give
    /// the same file, so that macros defined by it are equal across units.
    pub(crate) fn make(&mut self, name: &str, text: &[u8]) -> FileId {
        let fingerprint = Fingerprint::of_bytes("tx0 c made file v1", text);
        if let Some(&id) = self.made.get(&(name.to_owned(), fingerprint)) {
            return id;
        }
        let identity = PathBuf::from(format!("<{}>", fingerprint.to_hex()));
        let id = self.add(identity, PathBuf::from(name), text.into()).expect("room for a made file");
        self.made.insert((name.to_owned(), fingerprint), id);
        id
    }

    /// The file and offset of a file location.
    pub(crate) fn locate(&self, loc: Loc) -> (FileId, u32) {
        debug_assert!(loc.is_file());
        let index = self.all.partition_point(|f| f.base <= loc.0) - 1;
        let file = &self.all[index];
        (FileId(small(index)), loc.0 - file.base)
    }
}
