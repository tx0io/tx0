//! Keys mapped to dense ids, and slots indexed by id.

use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::sync::OnceLock;

use crate::Key;
use crate::sync::{AtomicU32, Mutex};

const SHARDS: usize = 64;
const FIRST_SEGMENT: usize = 64;
/// Enough segments for every id below `CAPACITY`.
const SEGMENTS: usize = 26;
const CAPACITY: u64 = (FIRST_SEGMENT as u64) * ((1 << SEGMENTS) - 1);

/// `SipHash` with fixed keys. The maps are only used for lookup and never iterated, so the
/// hasher cannot reach any result; fixing it keeps the work done identical from run to run.
type FixedState = BuildHasherDefault<DefaultHasher>;

/// Keys of one table, each with a slot of type `S`.
///
/// A key gets its id on first lookup, in arrival order, so ids depend on scheduling and must
/// never reach a fingerprint or an output. After that, a slot is found by indexing: the
/// slots live in segments of doubling size that are allocated once and never move, so reading
/// a slot takes no lock.
pub(crate) struct Keyed<K, S> {
    shards: Box<[Mutex<HashMap<K, u32, FixedState>>]>,
    next: AtomicU32,
    segments: [Segment<K, S>; SEGMENTS],
}

type Segment<K, S> = OnceLock<Box<[Entry<K, S>]>>;

struct Entry<K, S> {
    /// Set before the id is published in a shard.
    key: OnceLock<K>,
    slot: S,
}

impl<K: Key, S: Default> Keyed<K, S> {
    pub(crate) fn new() -> Self {
        Self {
            shards: (0..SHARDS).map(|_| Mutex::default()).collect(),
            next: AtomicU32::new(0),
            segments: std::array::from_fn(|_| OnceLock::new()),
        }
    }

    /// The id of `key`, assigned on first use.
    ///
    /// # Panics
    ///
    /// When a table has `CAPACITY` keys.
    pub(crate) fn id(&self, key: &K) -> u32 {
        let hash = FixedState::default().hash_one(key);
        let shard = &self.shards[usize::try_from(hash >> 58).expect("six bits fit")];
        let mut map = shard.lock();
        if let Some(&id) = map.get(key) {
            return id;
        }
        let id = self.next.fetch_add(1);
        assert!(u64::from(id) < CAPACITY, "fewer than {CAPACITY} keys per table");
        let fresh = self.entry(id).key.set(key.clone());
        debug_assert!(fresh.is_ok(), "ids are handed out once");
        map.insert(key.clone(), id);
        id
    }

    pub(crate) fn key(&self, id: u32) -> &K {
        self.entry(id).key.get().expect("the key of a published id is set")
    }

    /// The key of `id`, unless another thread is still adding it.
    pub(crate) fn try_key(&self, id: u32) -> Option<&K> {
        self.entry(id).key.get()
    }

    pub(crate) fn slot(&self, id: u32) -> &S {
        &self.entry(id).slot
    }

    /// The number of ids handed out. Only exact while no other thread adds keys.
    pub(crate) fn len(&self) -> u32 {
        self.next.load()
    }

    fn entry(&self, id: u32) -> &Entry<K, S> {
        let (segment, offset) = locate(id);
        let entries = self.segments[segment].get_or_init(|| {
            (0..FIRST_SEGMENT << segment)
                .map(|_| Entry { key: OnceLock::new(), slot: S::default() })
                .collect()
        });
        &entries[offset]
    }
}

/// Segment `k` holds `FIRST_SEGMENT << k` slots, starting at id `FIRST_SEGMENT * (2^k - 1)`.
fn locate(id: u32) -> (usize, usize) {
    let first = FIRST_SEGMENT as u64;
    let scaled = u64::from(id) / first + 1;
    let segment = scaled.ilog2();
    let start = first * ((1 << segment) - 1);
    (segment as usize, usize::try_from(u64::from(id) - start).expect("offset fits"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_tile_the_ids() {
        let mut expected = (0, 0);
        for id in 0..100_000 {
            let found = locate(id);
            if found != expected {
                assert_eq!(found, (expected.0 + 1, 0), "id {id}");
                assert_eq!(expected.1, FIRST_SEGMENT << expected.0, "segment {} is full", expected.0);
            }
            expected = (found.0, found.1 + 1);
        }
        assert_eq!(
            locate(u32::try_from(CAPACITY - 1).unwrap()),
            (SEGMENTS - 1, (FIRST_SEGMENT << (SEGMENTS - 1)) - 1)
        );
    }

    #[test]
    fn ids_are_dense_and_stable() {
        let keyed: Keyed<u64, ()> = Keyed::new();
        let ids: Vec<u32> = (0..1000).map(|k| keyed.id(&(k * 7))).collect();
        assert_eq!(ids, (0..1000).collect::<Vec<_>>());
        assert_eq!(keyed.id(&21), 3);
        assert_eq!(*keyed.key(3), 21);
        assert_eq!(keyed.len(), 1000);
    }
}
