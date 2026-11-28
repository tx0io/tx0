//! Model packs: compiled rows as tables that are read in place.

use std::fmt;

use tx0_fingerprint::Fingerprint;
use tx0_ir::FuncKey;
use tx0_store::{Table, TableBuilder, TableError};
use tx0_summary::{DecodeError, Summary};

use crate::compile::Compiled;
use crate::rows::{Header, Provenance, Selector};
use crate::taint::{self, Models};

const ENTRY_DOMAIN: &str = "tx0 model entry";
const PACK_DOMAIN: &str = "tx0 model pack";
const FLAG_SUBTYPES: u8 = 1;
/// Provenance, flags, fingerprint.
const ENTRY_HEAD: usize = 2 + 32;

/// Why bytes are not a model pack.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PackError {
    Table(TableError),
    /// A section is missing.
    Section(&'static str),
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Table(e) => write!(f, "model pack: {e}"),
            Self::Section(s) => write!(f, "model pack has no section `{s}`"),
        }
    }
}

impl std::error::Error for PackError {}

impl From<TableError> for PackError {
    fn from(e: TableError) -> Self {
        Self::Table(e)
    }
}

const SECTIONS: [&str; 4] = ["exact", "meta", "patterns", "taint"];

/// The model of one function in a pack.
#[derive(Clone, Copy, Debug)]
pub struct ModelEntry<'a> {
    pub provenance: Provenance,
    /// The row applies to overriding methods of subtypes too.
    pub subtypes: bool,
    /// The fingerprint of the entry, which a summary that reads it records.
    pub fingerprint: Fingerprint,
    /// The encoded summary.
    pub bytes: &'a [u8],
}

impl ModelEntry<'_> {
    /// Decodes the summary.
    ///
    /// # Errors
    ///
    /// If the pack is damaged.
    pub fn summary(&self) -> Result<Summary, DecodeError> {
        Summary::decode(self.bytes)
    }
}

/// A compiled model pack, read in place from `B`: the bytes of a file, a map, or a buffer.
///
/// Exact selectors are keys of a sorted table, so a lookup is a binary search; patterns
/// (`*` owners, method prefixes) are tried in the order of the files after that.
#[derive(Clone)]
pub struct ModelPack<B = Vec<u8>> {
    outer: Table<B>,
    /// Byte ranges of the sections in [`SECTIONS`] order.
    ranges: [(usize, usize); 4],
}

impl<B: AsRef<[u8]>> fmt::Debug for ModelPack<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ModelPack").field("bytes", &self.bytes().len()).finish()
    }
}

/// The key of a pack entry: `owner.method`, a zero byte, and the arity or `*`.
fn entry_key(qualified: &str, arity: Option<usize>) -> Vec<u8> {
    let mut k = qualified.as_bytes().to_vec();
    k.push(0);
    match arity {
        Some(n) => k.extend_from_slice(n.to_string().as_bytes()),
        None => k.push(b'*'),
    }
    k
}

/// `owner.method` and the arity of a function key: Java keys end in their parameter
/// types, `Map.get(Object)`; others have no arity.
#[must_use]
pub fn func_selector(func: &FuncKey) -> (String, Option<usize>) {
    let path = &*func.path;
    let (head, arity) = match path.strip_suffix(')').and_then(|p| p.split_once('(')) {
        Some((head, params)) => {
            let mut depth = 0i32;
            let mut n = usize::from(!params.trim().is_empty());
            for c in params.chars() {
                match c {
                    '<' | '(' | '[' => depth += 1,
                    '>' | ')' | ']' => depth -= 1,
                    ',' if depth == 0 => n += 1,
                    _ => {}
                }
            }
            (head, Some(n))
        }
        None => (path, None),
    };
    let qualified =
        if func.package.is_empty() { head.to_owned() } else { format!("{}.{head}", func.package) };
    (qualified, arity)
}

fn entry_value(c: &Compiled) -> Vec<u8> {
    let bytes = c.summary.encode();
    let fp = Fingerprint::of_bytes(ENTRY_DOMAIN, &bytes);
    let mut v = Vec::with_capacity(ENTRY_HEAD + bytes.len());
    v.push(c.provenance as u8);
    v.push(if c.subtypes { FLAG_SUBTYPES } else { 0 });
    v.extend_from_slice(fp.as_bytes());
    v.extend_from_slice(&bytes);
    v
}

fn read_entry(v: &[u8]) -> Option<ModelEntry<'_>> {
    let head = v.get(..ENTRY_HEAD)?;
    Some(ModelEntry {
        provenance: Provenance::from_byte(head[0]),
        subtypes: head[1] & FLAG_SUBTYPES != 0,
        fingerprint: Fingerprint::from_bytes(head[2..34].try_into().ok()?),
        bytes: &v[ENTRY_HEAD..],
    })
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&u32::try_from(s.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn take_str<'a>(v: &mut &'a [u8]) -> Option<&'a str> {
    let n = u32::from_le_bytes(v.get(..4)?.try_into().ok()?) as usize;
    let s = std::str::from_utf8(v.get(4..4 + n)?).ok()?;
    *v = &v[4 + n..];
    Some(s)
}

/// Writes a pack.
pub(crate) fn build(header: &Header, groups: &[(Selector, Compiled)], taint_lines: &[String]) -> Vec<u8> {
    let mut exact = TableBuilder::new();
    let mut patterns = TableBuilder::new();
    let mut ordinal = 0u32;
    for (sel, c) in groups {
        if sel.is_exact() {
            exact.insert(entry_key(&format!("{}.{}", sel.owner, sel.method), sel.arity), entry_value(c));
        } else {
            let mut v = Vec::new();
            put_str(&mut v, &sel.to_string());
            put_str(&mut v, &c.except.join("\n"));
            v.extend_from_slice(&entry_value(c));
            patterns.insert(ordinal.to_be_bytes(), v);
            ordinal += 1;
        }
    }
    let mut meta = TableBuilder::new();
    meta.insert("package", header.package.as_str());
    meta.insert("version", header.version.as_str());
    meta.insert("lang", header.lang.as_str());
    let mut taint = TableBuilder::new();
    for (i, line) in (0u32..).zip(taint_lines) {
        taint.insert(i.to_be_bytes(), line.as_str());
    }
    let mut outer = TableBuilder::new();
    outer.insert("exact", exact.finish());
    outer.insert("meta", meta.finish());
    outer.insert("patterns", patterns.finish());
    outer.insert("taint", taint.finish());
    outer.finish()
}

impl<B: AsRef<[u8]>> ModelPack<B> {
    /// Opens a pack. Reads the headers of its sections and nothing else.
    ///
    /// # Errors
    ///
    /// If the bytes are not a pack.
    pub fn open(bytes: B) -> Result<Self, PackError> {
        let outer = Table::open(bytes)?;
        let base = outer.bytes().as_ptr() as usize;
        let mut ranges = [(0, 0); 4];
        for (i, name) in SECTIONS.iter().enumerate() {
            let v = outer.get(name.as_bytes()).ok_or(PackError::Section(name))?;
            Table::open(v)?;
            ranges[i] = (v.as_ptr() as usize - base, v.len());
        }
        Ok(Self { outer, ranges })
    }

    fn section(&self, i: usize) -> Table<&[u8]> {
        let (at, len) = self.ranges[i];
        Table::open(&self.outer.bytes()[at..at + len]).expect("checked when opened")
    }

    /// The bytes of the pack, as written to a file.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        self.outer.bytes()
    }

    /// The content address of the pack.
    #[must_use]
    pub fn fingerprint(&self) -> Fingerprint {
        Fingerprint::of_bytes(PACK_DOMAIN, self.bytes())
    }

    /// The header the pack was compiled from.
    #[must_use]
    pub fn header(&self) -> Header {
        let meta = self.section(1);
        let get =
            |k: &str| String::from_utf8_lossy(meta.get_ref(k.as_bytes()).unwrap_or_default()).into_owned();
        Header { package: get("package"), version: get("version"), lang: get("lang") }
    }

    /// The number of exact entries and of patterns.
    #[must_use]
    pub fn len(&self) -> (usize, usize) {
        (self.section(0).len(), self.section(2).len())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == (0, 0)
    }

    /// The model of `owner.method` with `arity` arguments (`None`: not known): an entry
    /// for that arity, else one for every arity, else the first pattern that matches.
    #[must_use]
    pub fn lookup(&self, qualified: &str, arity: Option<usize>) -> Option<ModelEntry<'_>> {
        let exact = self.section(0);
        let any = exact.get_ref(&entry_key(qualified, None));
        let hit = if arity.is_some() {
            exact.get_ref(&entry_key(qualified, arity)).or(any)
        } else {
            let mut prefix = qualified.as_bytes().to_vec();
            prefix.push(0);
            any.or_else(|| exact.prefixed_ref(&prefix).next().map(|(_, v)| v))
        };
        if let Some(v) = hit {
            return read_entry(v);
        }
        let (owner, method) = qualified.rsplit_once('.')?;
        for (_, v) in self.section(2).iter_ref() {
            let mut rest = v;
            let sel = take_str(&mut rest).and_then(Selector::parse)?;
            let except = take_str(&mut rest)?;
            let arity_ok = match (sel.arity, arity) {
                (Some(a), Some(b)) => a == b,
                (Some(_), None) => false,
                (None, _) => true,
            };
            if arity_ok
                && sel.matches(owner, method, arity.unwrap_or(0))
                && !except.split('\n').any(|e| e == method)
            {
                return read_entry(rest);
            }
        }
        None
    }

    /// The model of a function, by its stable key.
    #[must_use]
    pub fn get(&self, func: &FuncKey) -> Option<ModelEntry<'_>> {
        let (qualified, arity) = func_selector(func);
        self.lookup(&qualified, arity)
    }

    /// The model of a method of a type, or the model of the method it overrides in one of
    /// `supertypes` (qualified, nearest first) where that row covers subtypes.
    #[must_use]
    pub fn get_inherited(
        &self,
        owner: &str,
        method: &str,
        arity: Option<usize>,
        supertypes: &[&str],
    ) -> Option<ModelEntry<'_>> {
        if let Some(e) = self.lookup(&format!("{owner}.{method}"), arity) {
            return Some(e);
        }
        supertypes.iter().find_map(|s| self.lookup(&format!("{s}.{method}"), arity).filter(|e| e.subtypes))
    }

    /// The taint rows of the pack, in the order of the files.
    #[must_use]
    pub fn taint_lines(&self) -> Vec<String> {
        self.section(3).iter_ref().map(|(_, v)| String::from_utf8_lossy(v).into_owned()).collect()
    }

    /// The taint models of the pack, as [`Models::parse`] reads them from the source files.
    ///
    /// # Panics
    ///
    /// If a taint row of the pack does not read back, which a pack written by
    /// [`crate::compile`] rules out.
    #[must_use]
    pub fn taint_models(&self) -> Models {
        let mut models = Models::default();
        for line in self.taint_lines() {
            models.push(taint::parse_line(&line).expect("taint rows of a pack read back"));
        }
        models
    }

    /// Every exact entry: the selector and the entry, in key order.
    pub fn entries(&self) -> impl Iterator<Item = (String, Option<usize>, ModelEntry<'_>)> + '_ {
        let exact = self.section(0);
        (0..exact.len()).filter_map(move |i| {
            let (k, v) = exact.entry_ref(i)?;
            let zero = k.iter().position(|b| *b == 0)?;
            let name = String::from_utf8_lossy(&k[..zero]).into_owned();
            let arity = std::str::from_utf8(&k[zero + 1..]).ok()?.parse().ok();
            Some((name, arity, read_entry(v)?))
        })
    }
}
