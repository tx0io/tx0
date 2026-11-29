//! A persistent map from stable keys to fingerprints, and the deltas that update it.
//!
//! A long-running process (the daemon) holds the latest fingerprint of each summary it has
//! seen computed as an [`Overlay`] over the mapped tables of the store. Requests run in
//! forked children that see the overlay as it was at the fork, without a copy. A child
//! that computes new summaries writes a [`Delta`] next to the daemon's socket; the daemon
//! applies deltas in the order the requests arrived ([`InOrder`]), so every request sees
//! the effects of every earlier request that has finished, and of nothing else.
//!
//! The overlay is a big-endian Patricia trie (Okasaki and Gill 1998) over the first 64
//! bits of the key's fingerprint, with shared nodes: a copy is a pointer copy, an update
//! copies one path. A delta is written to a temporary file and renamed into place, with a
//! checksum, so a child that dies leaves either a whole delta or none.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tx0_fingerprint::Fingerprint;

/// The value of a key that is gone. No content hashes to it.
pub const TOMBSTONE: Fingerprint = Fingerprint::from_bytes([0; 32]);

/// The fingerprint of a stable key, such as a function's `package.path`.
#[must_use]
pub fn key_of(stable: &str) -> Fingerprint {
    Fingerprint::of_bytes("tx0 stable key", stable.as_bytes())
}

fn prefix_of(key: &Fingerprint) -> u64 {
    let b = key.as_bytes();
    u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

#[derive(Debug)]
enum Node {
    /// Entries whose keys share the first 64 bits, sorted by key.
    Leaf(u64, Vec<(Fingerprint, Fingerprint)>),
    /// Keys that agree above `bit` with `prefix`; those with `bit` clear on the left.
    Branch { prefix: u64, bit: u64, left: Arc<Node>, right: Arc<Node> },
}

fn mask(k: u64, bit: u64) -> u64 {
    k & !(bit | (bit - 1))
}

fn highest_bit(x: u64) -> u64 {
    1u64 << x.ilog2()
}

fn join(p0: u64, t0: Arc<Node>, p1: u64, t1: Arc<Node>) -> Arc<Node> {
    let bit = highest_bit(p0 ^ p1);
    let prefix = mask(p0, bit);
    if p0 & bit == 0 {
        Arc::new(Node::Branch { prefix, bit, left: t0, right: t1 })
    } else {
        Arc::new(Node::Branch { prefix, bit, left: t1, right: t0 })
    }
}

fn node_prefix(n: &Node) -> u64 {
    match n {
        Node::Leaf(p, _) => *p,
        Node::Branch { prefix, .. } => *prefix,
    }
}

fn insert(node: &Arc<Node>, k: u64, key: Fingerprint, value: Fingerprint) -> (Arc<Node>, bool) {
    match &**node {
        Node::Leaf(p, items) if *p == k => {
            let mut items = items.clone();
            let added = match items.binary_search_by(|(x, _)| x.cmp(&key)) {
                Ok(i) => {
                    items[i].1 = value;
                    false
                }
                Err(i) => {
                    items.insert(i, (key, value));
                    true
                }
            };
            (Arc::new(Node::Leaf(k, items)), added)
        }
        Node::Branch { prefix, bit, left, right } if mask(k, *bit) == *prefix => {
            if k & bit == 0 {
                let (l, added) = insert(left, k, key, value);
                (
                    Arc::new(Node::Branch { prefix: *prefix, bit: *bit, left: l, right: Arc::clone(right) }),
                    added,
                )
            } else {
                let (r, added) = insert(right, k, key, value);
                (
                    Arc::new(Node::Branch { prefix: *prefix, bit: *bit, left: Arc::clone(left), right: r }),
                    added,
                )
            }
        }
        _ => {
            let leaf = Arc::new(Node::Leaf(k, vec![(key, value)]));
            (join(k, leaf, node_prefix(node), Arc::clone(node)), true)
        }
    }
}

/// The node without `key`, `None` if it became empty; `Some(same node)` if absent.
fn remove(node: &Arc<Node>, k: u64, key: &Fingerprint) -> (Option<Arc<Node>>, bool) {
    match &**node {
        Node::Leaf(p, items) if *p == k => match items.binary_search_by(|(x, _)| x.cmp(key)) {
            Ok(i) => {
                let mut items = items.clone();
                items.remove(i);
                (if items.is_empty() { None } else { Some(Arc::new(Node::Leaf(k, items))) }, true)
            }
            Err(_) => (Some(Arc::clone(node)), false),
        },
        Node::Branch { prefix, bit, left, right } if mask(k, *bit) == *prefix => {
            let go_left = k & bit == 0;
            let (child, removed) = remove(if go_left { left } else { right }, k, key);
            if !removed {
                return (Some(Arc::clone(node)), false);
            }
            let other = if go_left { right } else { left };
            let out = match child {
                None => Arc::clone(other),
                Some(c) if go_left => {
                    Arc::new(Node::Branch { prefix: *prefix, bit: *bit, left: c, right: Arc::clone(right) })
                }
                Some(c) => {
                    Arc::new(Node::Branch { prefix: *prefix, bit: *bit, left: Arc::clone(left), right: c })
                }
            };
            (Some(out), true)
        }
        _ => (Some(Arc::clone(node)), false),
    }
}

/// See the [module documentation](self).
#[derive(Clone, Debug, Default)]
pub struct Overlay {
    root: Option<Arc<Node>>,
    len: usize,
}

impl Overlay {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The fingerprint stored for `key`.
    #[must_use]
    pub fn get(&self, key: &Fingerprint) -> Option<Fingerprint> {
        let k = prefix_of(key);
        let mut node = self.root.as_deref()?;
        loop {
            match node {
                Node::Leaf(p, items) => {
                    if *p != k {
                        return None;
                    }
                    let i = items.binary_search_by(|(x, _)| x.cmp(key)).ok()?;
                    return Some(items[i].1);
                }
                Node::Branch { prefix, bit, left, right } => {
                    if mask(k, *bit) != *prefix {
                        return None;
                    }
                    node = if k & bit == 0 { left } else { right };
                }
            }
        }
    }

    /// Sets `key` to `value`.
    pub fn insert(&mut self, key: Fingerprint, value: Fingerprint) {
        let k = prefix_of(&key);
        match &self.root {
            None => {
                self.root = Some(Arc::new(Node::Leaf(k, vec![(key, value)])));
                self.len = 1;
            }
            Some(root) => {
                let (root, added) = insert(root, k, key, value);
                self.root = Some(root);
                self.len += usize::from(added);
            }
        }
    }

    /// Removes `key`.
    pub fn remove(&mut self, key: &Fingerprint) {
        if let Some(root) = &self.root {
            let (root, removed) = remove(root, prefix_of(key), key);
            self.root = root;
            self.len -= usize::from(removed);
        }
    }

    /// Applies a delta: its entries in order. A key that is gone is set to [`TOMBSTONE`],
    /// so it hides the entry of a table the overlay lies over.
    pub fn apply(&mut self, delta: &Delta) {
        for (stable, value) in &delta.entries {
            self.insert(key_of(stable), value.unwrap_or(TOMBSTONE));
        }
    }

    /// Every entry, sorted by key.
    #[must_use]
    pub fn entries(&self) -> Vec<(Fingerprint, Fingerprint)> {
        let mut out = Vec::with_capacity(self.len);
        let mut stack: Vec<&Node> = self.root.as_deref().into_iter().collect();
        while let Some(node) = stack.pop() {
            match node {
                Node::Leaf(_, items) => out.extend_from_slice(items),
                Node::Branch { left, right, .. } => {
                    stack.push(right);
                    stack.push(left);
                }
            }
        }
        out
    }

    /// Whether two overlays share their whole structure, which a copy without updates does.
    #[must_use]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.root, &other.root) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

const DELTA_MAGIC: &[u8; 4] = b"tx0D";
const DELTA_VERSION: u32 = 1;
const CHECKSUM_DOMAIN: &str = "tx0 delta checksum";

/// Updates of an overlay made by one request: stable key (as text, so the receiver can
/// write tables keyed by it) to fingerprint, or to nothing
/// for a key that is gone, in the order they were made.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Delta {
    pub entries: Vec<(String, Option<Fingerprint>)>,
}

impl Delta {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The bytes of the delta, with a checksum.
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + self.entries.len() * 64 + 32);
        out.extend_from_slice(DELTA_MAGIC);
        out.extend_from_slice(&DELTA_VERSION.to_le_bytes());
        out.extend_from_slice(&u32::try_from(self.entries.len()).unwrap_or(u32::MAX).to_le_bytes());
        for (stable, value) in &self.entries {
            out.extend_from_slice(&u32::try_from(stable.len()).unwrap_or(u32::MAX).to_le_bytes());
            out.extend_from_slice(stable.as_bytes());
            match value {
                Some(v) => {
                    out.push(1);
                    out.extend_from_slice(v.as_bytes());
                }
                None => out.push(0),
            }
        }
        let sum = Fingerprint::of_bytes(CHECKSUM_DOMAIN, &out);
        out.extend_from_slice(sum.as_bytes());
        out
    }

    /// Reads the output of [`Delta::encode`]; `None` for anything else, a cut or damaged
    /// delta included.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (body, sum) = bytes.split_at_checked(bytes.len().checked_sub(32)?)?;
        if Fingerprint::of_bytes(CHECKSUM_DOMAIN, body).as_bytes() != sum {
            return None;
        }
        if body.get(..4)? != DELTA_MAGIC || body.get(4..8)? != DELTA_VERSION.to_le_bytes() {
            return None;
        }
        let count = u32::from_le_bytes(body.get(8..12)?.try_into().ok()?) as usize;
        let fp = |at: usize| -> Option<Fingerprint> {
            Some(Fingerprint::from_bytes(body.get(at..at + 32)?.try_into().ok()?))
        };
        let mut entries = Vec::with_capacity(count.min(body.len() / 5));
        let mut at = 12;
        for _ in 0..count {
            let len = u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?) as usize;
            let key = std::str::from_utf8(body.get(at + 4..at + 4 + len)?).ok()?.to_owned();
            at += 4 + len;
            match *body.get(at)? {
                0 => {
                    entries.push((key, None));
                    at += 1;
                }
                1 => {
                    entries.push((key, Some(fp(at + 1)?)));
                    at += 33;
                }
                _ => return None,
            }
        }
        (at == body.len()).then_some(Self { entries })
    }

    /// Writes the delta as `dir/name`, through a temporary file renamed into place, so a
    /// reader sees the whole delta or none.
    ///
    /// # Errors
    ///
    /// On file system errors.
    pub fn write(&self, dir: &Path, name: &str) -> io::Result<PathBuf> {
        fs::create_dir_all(dir)?;
        let path = dir.join(name);
        let temp = Self::temp_path(dir, name, std::process::id());
        // Not synced: the rename makes it whole for readers, and only a running daemon
        // reads it, so it need not survive a crash of the system.
        let written = fs::File::create(&temp).and_then(|mut f| f.write_all(&self.encode()));
        if let Err(e) = written.and_then(|()| fs::rename(&temp, &path)) {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        Ok(path)
    }

    /// The temporary file process `pid` writes `dir/name` through. What a process that was
    /// killed while writing leaves behind.
    #[must_use]
    pub fn temp_path(dir: &Path, name: &str, pid: u32) -> PathBuf {
        dir.join(format!(".{name}.{pid}.tmp"))
    }

    /// Reads and removes `dir/name`. A missing or damaged delta is `None`; it is removed
    /// too.
    #[must_use]
    pub fn take(dir: &Path, name: &str) -> Option<Self> {
        let path = dir.join(name);
        let bytes = fs::read(&path).ok();
        let _ = fs::remove_file(&path);
        Self::decode(&bytes?)
    }
}

/// Releases results in the order their requests started, whatever order they finish in.
#[derive(Debug, Default)]
pub struct InOrder<T> {
    next: u64,
    started: u64,
    done: BTreeMap<u64, Option<T>>,
}

impl<T> InOrder<T> {
    #[must_use]
    pub fn new() -> Self {
        Self { next: 0, started: 0, done: BTreeMap::new() }
    }

    /// Registers a request and returns its number.
    pub fn start(&mut self) -> u64 {
        let n = self.started;
        self.started += 1;
        n
    }

    /// Records that request `n` finished, with a result or with none (it failed or was
    /// killed), and returns the results that are now due, in request order.
    pub fn finish(&mut self, n: u64, result: Option<T>) -> Vec<T> {
        if n >= self.next && n < self.started {
            self.done.insert(n, result);
        }
        let mut out = Vec::new();
        while let Some(r) = self.done.remove(&self.next) {
            out.extend(r);
            self.next += 1;
        }
        out
    }

    /// Requests started and not yet released.
    #[must_use]
    pub fn pending(&self) -> u64 {
        self.started - self.next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(i: u64) -> Fingerprint {
        key_of(&i.to_string())
    }

    #[test]
    fn the_overlay_agrees_with_a_sorted_map() {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut overlay = Overlay::new();
        let mut model = BTreeMap::new();
        let mut snapshots = Vec::new();
        for step in 0..5000 {
            let k = fp(next() % 700);
            if next() % 4 == 0 {
                overlay.remove(&k);
                model.remove(&k);
            } else {
                let v = fp(next());
                overlay.insert(k, v);
                model.insert(k, v);
            }
            assert_eq!(overlay.len(), model.len());
            if step % 500 == 0 {
                snapshots.push((overlay.clone(), model.clone()));
            }
        }
        let entries: Vec<_> = model.iter().map(|(k, v)| (*k, *v)).collect();
        assert_eq!(overlay.entries(), entries);
        for (k, v) in &model {
            assert_eq!(overlay.get(k), Some(*v));
        }
        assert_eq!(overlay.get(&fp(100_000)), None);
        // Earlier copies are unaffected by later updates.
        for (snap, model) in snapshots {
            let entries: Vec<_> = model.iter().map(|(k, v)| (*k, *v)).collect();
            assert_eq!(snap.entries(), entries);
        }
    }

    #[test]
    fn colliding_prefixes_share_a_leaf() {
        let a = Fingerprint::from_bytes([1; 32]);
        let mut b = [1; 32];
        b[31] = 2;
        let b = Fingerprint::from_bytes(b);
        let mut o = Overlay::new();
        o.insert(a, fp(1));
        o.insert(b, fp(2));
        assert_eq!((o.get(&a), o.get(&b), o.len()), (Some(fp(1)), Some(fp(2)), 2));
        o.remove(&a);
        assert_eq!((o.get(&a), o.get(&b), o.len()), (None, Some(fp(2)), 1));
        let copy = o.clone();
        assert!(copy.ptr_eq(&o));
    }

    #[test]
    fn deltas_round_trip_and_reject_damage() {
        let d =
            Delta { entries: vec![("a".into(), Some(fp(2))), ("b".into(), None), ("a".into(), Some(fp(4)))] };
        let bytes = d.encode();
        assert_eq!(Delta::decode(&bytes), Some(d.clone()));
        for cut in 0..bytes.len() {
            assert_eq!(Delta::decode(&bytes[..cut]), None);
        }
        let mut bad = bytes.clone();
        bad[20] ^= 1;
        assert_eq!(Delta::decode(&bad), None);
        let mut o = Overlay::new();
        o.insert(key_of("b"), fp(9));
        o.apply(&d);
        assert_eq!(o.entries().len(), 2);
        assert_eq!(o.get(&key_of("a")), Some(fp(4)));
        assert_eq!(o.get(&key_of("b")), Some(TOMBSTONE));
    }

    #[test]
    fn written_deltas_are_whole_or_absent() {
        let dir = tx0_testkit::TempDir::new();
        let d = Delta { entries: vec![("pkg.F".into(), Some(fp(2)))] };
        d.write(dir.path(), "7").unwrap();
        assert_eq!(Delta::take(dir.path(), "7"), Some(d));
        assert_eq!(Delta::take(dir.path(), "7"), None);
        // A child killed while writing leaves only a temporary file, which is not a delta.
        fs::write(dir.path().join(".8.1.tmp"), b"tx0D").unwrap();
        assert_eq!(Delta::take(dir.path(), "8"), None);
        fs::write(dir.path().join("9"), &Delta::default().encode()[..10]).unwrap();
        assert_eq!(Delta::take(dir.path(), "9"), None);
        assert!(!dir.path().join("9").exists());
    }

    #[test]
    fn results_are_released_in_request_order() {
        let mut q = InOrder::new();
        let (first, second, third, fourth) = (q.start(), q.start(), q.start(), q.start());
        assert_eq!(q.finish(third, Some("third")), Vec::<&str>::new());
        assert_eq!(q.finish(second, None), Vec::<&str>::new());
        assert_eq!(q.finish(first, Some("first")), vec!["first", "third"]);
        assert_eq!(q.pending(), 1);
        assert_eq!(q.finish(first, Some("again")), Vec::<&str>::new());
        assert_eq!(q.finish(fourth, Some("fourth")), vec!["fourth"]);
        assert_eq!(q.pending(), 0);
    }
}
