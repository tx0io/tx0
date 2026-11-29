//! Persistent maps from `u32` keys: hash-consed big-endian Patricia tries.
//!
//! A [`PMap`] is the id of a trie node in a [`Maps`] store, so it is `Copy` and forking a
//! state is copying an id. Nodes are hash-consed: a map's shape depends only on its
//! contents (Okasaki and Gill 1998), so equal maps in one store have equal ids, and
//! [`PMap::ptr_eq`] is equality. Joins and unions skip shared or equal subtrees without
//! visiting them, which is what makes joins of forked states cheap (Filliâtre and Conchon
//! 2006).
//!
//! Iteration is in increasing key order.

use std::fmt;
use std::hash::Hash;
use std::marker::PhantomData;

use crate::arena::Arena;
use crate::intern::{Hasher, Intern};

/// A persistent map from `u32` to `V`, stored in a [`Maps<V>`].
pub struct PMap<V> {
    root: u32,
    _values: PhantomData<fn() -> V>,
}

const EMPTY: u32 = u32::MAX;

impl<V> Clone for PMap<V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<V> Copy for PMap<V> {}

impl<V> PartialEq for PMap<V> {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root
    }
}

impl<V> Eq for PMap<V> {}

impl<V> Hash for PMap<V> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.root.hash(state);
    }
}

impl<V> fmt::Debug for PMap<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PMap({})", self.root)
    }
}

impl<V> Default for PMap<V> {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<V> PMap<V> {
    /// The empty map, valid in every store.
    pub const EMPTY: Self = Self { root: EMPTY, _values: PhantomData };

    const fn at(root: u32) -> Self {
        Self { root, _values: PhantomData }
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.root == EMPTY
    }

    /// Whether the two maps are the same node. Within one store this is equality of
    /// contents, since nodes are hash-consed.
    #[must_use]
    pub const fn ptr_eq(self, other: Self) -> bool {
        self.root == other.root
    }

    /// The node id, for hashing a map into a key of its own.
    #[must_use]
    pub const fn id(self) -> u32 {
        self.root
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Node<V> {
    Leaf {
        key: u32,
        value: V,
    },
    /// Keys below share `prefix` above `bit`; keys with `bit` clear go left.
    Branch {
        prefix: u32,
        bit: u32,
        left: u32,
        right: u32,
        len: u32,
    },
}

/// The store of [`PMap`] nodes for values of type `V`.
pub struct Maps<V> {
    nodes: Arena<Node<V>>,
    table: Intern,
}

impl<V> fmt::Debug for Maps<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Maps").field("nodes", &self.nodes.len()).finish_non_exhaustive()
    }
}

impl<V: Copy + Eq + Hash> Default for Maps<V> {
    fn default() -> Self {
        Self::new()
    }
}

/// A word for hashing values into node hashes.
fn value_word<V: Hash>(value: &V) -> u64 {
    struct W(Hasher);
    impl std::hash::Hasher for W {
        fn finish(&self) -> u64 {
            self.0.finish()
        }
        fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 = self.0.add(u64::from(b));
            }
        }
        fn write_u8(&mut self, i: u8) {
            self.0 = self.0.add(u64::from(i));
        }
        fn write_u16(&mut self, i: u16) {
            self.0 = self.0.add(u64::from(i));
        }
        fn write_u32(&mut self, i: u32) {
            self.0 = self.0.add(u64::from(i));
        }
        fn write_u64(&mut self, i: u64) {
            self.0 = self.0.add(i);
        }
        fn write_usize(&mut self, i: usize) {
            self.0 = self.0.add(i as u64);
        }
    }
    let mut w = W(Hasher::new(0x706d_6170));
    value.hash(&mut w);
    std::hash::Hasher::finish(&w)
}

impl<V: Copy + Eq + Hash> Maps<V> {
    #[must_use]
    pub fn new() -> Self {
        Self { nodes: Arena::new(), table: Intern::default() }
    }

    /// Drops every map and keeps the allocations. Maps made before are invalid afterwards,
    /// except [`PMap::EMPTY`].
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.table.clear();
    }

    /// Number of distinct nodes ever made since the last clear.
    #[must_use]
    pub fn nodes(&self) -> usize {
        self.nodes.len()
    }

    /// Bytes reserved by the store.
    #[must_use]
    pub fn reserved_bytes(&self) -> usize {
        self.nodes.reserved_bytes() + self.table.reserved_bytes()
    }

    fn node(&self, id: u32) -> Node<V> {
        *self.nodes.get(id)
    }

    fn make(&mut self, node: Node<V>) -> u32 {
        let h = match node {
            Node::Leaf { key, value } => Hasher::new(1).add(u64::from(key)).add(value_word(&value)),
            Node::Branch { prefix, bit, left, right, .. } => Hasher::new(2)
                .add(u64::from(prefix) | (u64::from(bit) << 32))
                .add(u64::from(left) | (u64::from(right) << 32)),
        };
        match self.table.find(h.finish(), |id| *self.nodes.get(id) == node) {
            Ok(id) => id,
            Err(vacant) => {
                let id = self.nodes.alloc(node);
                self.table.insert(vacant, id);
                id
            }
        }
    }

    fn leaf(&mut self, key: u32, value: V) -> u32 {
        self.make(Node::Leaf { key, value })
    }

    fn size(&self, id: u32) -> u32 {
        match id {
            EMPTY => 0,
            _ => match self.node(id) {
                Node::Leaf { .. } => 1,
                Node::Branch { len, .. } => len,
            },
        }
    }

    /// A branch over two non-empty subtrees in key order, or the one that is not empty.
    fn branch(&mut self, prefix: u32, bit: u32, left: u32, right: u32) -> u32 {
        if left == EMPTY {
            return right;
        }
        if right == EMPTY {
            return left;
        }
        let len = self.size(left) + self.size(right);
        self.make(Node::Branch { prefix, bit, left, right, len })
    }

    /// Joins two non-empty trees whose key sets have different prefixes `p0` and `p1`.
    fn link(&mut self, p0: u32, t0: u32, p1: u32, t1: u32) -> u32 {
        let bit = highest_bit(p0 ^ p1);
        let prefix = mask_above(p0, bit);
        let len = self.size(t0) + self.size(t1);
        let node = if p0 & bit == 0 {
            Node::Branch { prefix, bit, left: t0, right: t1, len }
        } else {
            Node::Branch { prefix, bit, left: t1, right: t0, len }
        };
        self.make(node)
    }

    /// A key representative of the tree's prefix.
    fn prefix_of(&self, id: u32) -> u32 {
        match self.node(id) {
            Node::Leaf { key, .. } => key,
            Node::Branch { prefix, .. } => prefix,
        }
    }

    /// The value at `key`.
    #[must_use]
    pub fn get(&self, map: PMap<V>, key: u32) -> Option<V> {
        let mut id = map.root;
        while id != EMPTY {
            match self.node(id) {
                Node::Leaf { key: k, value } => return (k == key).then_some(value),
                Node::Branch { prefix, bit, left, right, .. } => {
                    if mask_above(key, bit) != prefix {
                        return None;
                    }
                    id = if key & bit == 0 { left } else { right };
                }
            }
        }
        None
    }

    #[must_use]
    pub fn contains(&self, map: PMap<V>, key: u32) -> bool {
        self.get(map, key).is_some()
    }

    /// Number of entries.
    #[must_use]
    pub fn len(&self, map: PMap<V>) -> usize {
        self.size(map.root) as usize
    }

    /// The map with `key` bound to `value`. Returns `map` itself when it already binds
    /// `key` to `value`.
    pub fn insert(&mut self, map: PMap<V>, key: u32, value: V) -> PMap<V> {
        PMap::at(self.insert_in(map.root, key, value))
    }

    fn insert_in(&mut self, id: u32, key: u32, value: V) -> u32 {
        if id == EMPTY {
            return self.leaf(key, value);
        }
        match self.node(id) {
            Node::Leaf { key: k, value: v } => {
                if k == key {
                    if v == value { id } else { self.leaf(key, value) }
                } else {
                    let l = self.leaf(key, value);
                    self.link(key, l, k, id)
                }
            }
            Node::Branch { prefix, bit, left, right, .. } => {
                if mask_above(key, bit) != prefix {
                    let l = self.leaf(key, value);
                    return self.link(key, l, prefix, id);
                }
                if key & bit == 0 {
                    let l = self.insert_in(left, key, value);
                    if l == left { id } else { self.branch(prefix, bit, l, right) }
                } else {
                    let r = self.insert_in(right, key, value);
                    if r == right { id } else { self.branch(prefix, bit, left, r) }
                }
            }
        }
    }

    /// The map without `key`.
    pub fn remove(&mut self, map: PMap<V>, key: u32) -> PMap<V> {
        PMap::at(self.remove_in(map.root, key))
    }

    fn remove_in(&mut self, id: u32, key: u32) -> u32 {
        if id == EMPTY {
            return EMPTY;
        }
        match self.node(id) {
            Node::Leaf { key: k, .. } => {
                if k == key {
                    EMPTY
                } else {
                    id
                }
            }
            Node::Branch { prefix, bit, left, right, .. } => {
                if mask_above(key, bit) != prefix {
                    return id;
                }
                if key & bit == 0 {
                    let l = self.remove_in(left, key);
                    if l == left { id } else { self.branch(prefix, bit, l, right) }
                } else {
                    let r = self.remove_in(right, key);
                    if r == right { id } else { self.branch(prefix, bit, left, r) }
                }
            }
        }
    }

    /// The entries in increasing key order.
    #[must_use]
    pub fn iter(&self, map: PMap<V>) -> Iter<'_, V> {
        let mut stack = Vec::new();
        if map.root != EMPTY {
            stack.push(map.root);
        }
        Iter { maps: self, stack }
    }

    /// Calls `f` on every entry in increasing key order, without allocating.
    pub fn for_each(&self, map: PMap<V>, f: &mut impl FnMut(u32, V)) {
        if map.root != EMPTY {
            self.for_each_in(map.root, f);
        }
    }

    fn for_each_in(&self, id: u32, f: &mut impl FnMut(u32, V)) {
        match self.node(id) {
            Node::Leaf { key, value } => f(key, value),
            Node::Branch { left, right, .. } => {
                self.for_each_in(left, f);
                self.for_each_in(right, f);
            }
        }
    }

    /// The map of the keys bound in both maps, to `f(key, a, b)`, without the keys where
    /// `f` returns `None`: the join of two states whose missing keys mean "unknown".
    ///
    /// Equal subtrees are kept without calling `f`, so `f(k, v, v)` must be `Some(v)`.
    pub fn join_with(
        &mut self,
        a: PMap<V>,
        b: PMap<V>,
        f: &mut impl FnMut(u32, V, V) -> Option<V>,
    ) -> PMap<V> {
        PMap::at(self.inter(a.root, b.root, f))
    }

    #[allow(clippy::many_single_char_names)]
    fn inter(&mut self, a: u32, b: u32, f: &mut impl FnMut(u32, V, V) -> Option<V>) -> u32 {
        if a == b {
            return a;
        }
        if a == EMPTY || b == EMPTY {
            return EMPTY;
        }
        match (self.node(a), self.node(b)) {
            (Node::Leaf { key, value }, _) => match self.get(PMap::at(b), key) {
                Some(w) => f(key, value, w).map_or(EMPTY, |v| if v == value { a } else { self.leaf(key, v) }),
                None => EMPTY,
            },
            (_, Node::Leaf { key, value }) => match self.get(PMap::at(a), key) {
                Some(v) => f(key, v, value).map_or(EMPTY, |r| if r == value { b } else { self.leaf(key, r) }),
                None => EMPTY,
            },
            (
                Node::Branch { prefix: p, bit: m, left: l0, right: r0, .. },
                Node::Branch { prefix: q, bit: n, left: l1, right: r1, .. },
            ) => {
                if m == n && p == q {
                    let l = self.inter(l0, l1, f);
                    let r = self.inter(r0, r1, f);
                    if l == l0 && r == r0 {
                        a
                    } else if l == l1 && r == r1 {
                        b
                    } else {
                        self.branch(p, m, l, r)
                    }
                } else if m > n && mask_above(q, m) == p {
                    // b lies in one half of a.
                    if q & m == 0 { self.inter(l0, b, f) } else { self.inter(r0, b, f) }
                } else if n > m && mask_above(p, n) == q {
                    if p & n == 0 { self.inter(a, l1, f) } else { self.inter(a, r1, f) }
                } else {
                    EMPTY
                }
            }
        }
    }

    /// The map of the keys bound in either map; keys bound in both go to `f(key, a, b)`:
    /// the join of two states whose missing keys mean "nothing known to be there yet".
    ///
    /// Equal subtrees are kept without calling `f`, so `f(k, v, v)` must be `v`.
    pub fn union_with(&mut self, a: PMap<V>, b: PMap<V>, f: &mut impl FnMut(u32, V, V) -> V) -> PMap<V> {
        PMap::at(self.union(a.root, b.root, f))
    }

    #[allow(clippy::many_single_char_names)]
    fn union(&mut self, a: u32, b: u32, f: &mut impl FnMut(u32, V, V) -> V) -> u32 {
        if a == b || b == EMPTY {
            return a;
        }
        if a == EMPTY {
            return b;
        }
        match (self.node(a), self.node(b)) {
            (Node::Leaf { key, value }, _) => {
                self.insert_with(b, key, value, &mut |k, v, w| f(k, v, w), true)
            }
            (_, Node::Leaf { key, value }) => {
                self.insert_with(a, key, value, &mut |k, v, w| f(k, v, w), false)
            }
            (
                Node::Branch { prefix: p, bit: m, left: l0, right: r0, .. },
                Node::Branch { prefix: q, bit: n, left: l1, right: r1, .. },
            ) => {
                if m == n && p == q {
                    let l = self.union(l0, l1, f);
                    let r = self.union(r0, r1, f);
                    if l == l0 && r == r0 {
                        a
                    } else if l == l1 && r == r1 {
                        b
                    } else {
                        self.branch(p, m, l, r)
                    }
                } else if m > n && mask_above(q, m) == p {
                    if q & m == 0 {
                        let l = self.union(l0, b, f);
                        self.branch(p, m, l, r0)
                    } else {
                        let r = self.union(r0, b, f);
                        self.branch(p, m, l0, r)
                    }
                } else if n > m && mask_above(p, n) == q {
                    if p & n == 0 {
                        let l = self.union(a, l1, f);
                        self.branch(q, n, l, r1)
                    } else {
                        let r = self.union(a, r1, f);
                        self.branch(q, n, l1, r)
                    }
                } else {
                    let pa = self.prefix_of(a);
                    let pb = self.prefix_of(b);
                    self.link(pa, a, pb, b)
                }
            }
        }
    }

    /// Inserts `key -> value` into the tree `id`, combining with an existing value by `f`;
    /// `left` says whether the new value is the left operand of `f`.
    fn insert_with(
        &mut self,
        id: u32,
        key: u32,
        value: V,
        f: &mut impl FnMut(u32, V, V) -> V,
        left: bool,
    ) -> u32 {
        let combined = match self.get(PMap::at(id), key) {
            Some(old) if old == value => return id,
            Some(old) => {
                if left {
                    f(key, value, old)
                } else {
                    f(key, old, value)
                }
            }
            None => value,
        };
        self.insert_in(id, key, combined)
    }
}

/// An iterator over a map's entries in increasing key order.
pub struct Iter<'a, V> {
    maps: &'a Maps<V>,
    stack: Vec<u32>,
}

impl<V> fmt::Debug for Iter<'_, V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Iter").finish_non_exhaustive()
    }
}

impl<V: Copy> Iterator for Iter<'_, V> {
    type Item = (u32, V);

    fn next(&mut self) -> Option<(u32, V)> {
        while let Some(id) = self.stack.pop() {
            match *self.maps.nodes.get(id) {
                Node::Leaf { key, value } => return Some((key, value)),
                Node::Branch { left, right, .. } => {
                    self.stack.push(right);
                    self.stack.push(left);
                }
            }
        }
        None
    }
}

#[inline]
const fn highest_bit(x: u32) -> u32 {
    1 << x.ilog2()
}

/// The bits of `key` above `bit`.
#[inline]
const fn mask_above(key: u32, bit: u32) -> u32 {
    key & !((bit << 1).wrapping_sub(1))
}
