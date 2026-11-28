//! An open-addressing table of `u32` ids for hash-consing.
//!
//! The table stores only ids and the low half of their hashes; the caller compares
//! candidates with the item an id stands for. Clearing keeps the allocation.

/// A slot: the id, or `EMPTY`, and 32 bits of its hash.
#[derive(Clone, Copy)]
struct Slot {
    id: u32,
    hash: u32,
}

const EMPTY: u32 = u32::MAX;

/// A free slot found by [`Intern::find`].
#[derive(Clone, Copy)]
pub(crate) struct Vacant {
    index: usize,
    hash: u32,
}

#[derive(Default)]
pub(crate) struct Intern {
    slots: Vec<Slot>,
    len: usize,
}

impl Intern {
    /// The id equal to the item with `hash` according to `eq`, or the place where a new id
    /// for it goes with [`Intern::insert`].
    #[inline]
    pub(crate) fn find(&mut self, hash: u64, mut eq: impl FnMut(u32) -> bool) -> Result<u32, Vacant> {
        if (self.len + 1) * 8 > self.slots.len() * 7 {
            self.grow();
        }
        // Only these 32 bits are kept, so positions come from them too and a grow needs no
        // access to the items.
        #[allow(clippy::cast_possible_truncation)]
        let short = hash as u32;
        let mask = self.slots.len() - 1;
        let mut i = Self::position(short) & mask;
        loop {
            let slot = self.slots[i];
            if slot.id == EMPTY {
                return Err(Vacant { index: i, hash: short });
            }
            if slot.hash == short && eq(slot.id) {
                return Ok(slot.id);
            }
            i = (i + 1) & mask;
        }
    }

    /// Stores `id` at the place `find` returned; no other call may come in between.
    #[inline]
    pub(crate) fn insert(&mut self, vacant: Vacant, id: u32) {
        self.slots[vacant.index] = Slot { id, hash: vacant.hash };
        self.len += 1;
    }

    fn grow(&mut self) {
        let size = (self.slots.len() * 2).max(64);
        let old = std::mem::replace(&mut self.slots, vec![Slot { id: EMPTY, hash: 0 }; size]);
        let mask = size - 1;
        for slot in old.into_iter().filter(|s| s.id != EMPTY) {
            let mut i = Self::position(slot.hash) & mask;
            while self.slots[i].id != EMPTY {
                i = (i + 1) & mask;
            }
            self.slots[i] = slot;
        }
    }

    #[inline]
    fn position(short: u32) -> usize {
        (u64::from(short).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize
    }

    pub(crate) fn clear(&mut self) {
        self.slots.fill(Slot { id: EMPTY, hash: 0 });
        self.len = 0;
    }

    pub(crate) fn reserved_bytes(&self) -> usize {
        self.slots.capacity() * size_of::<Slot>()
    }
}

/// A fast, non-cryptographic hash of a few words, for hash-consing.
#[derive(Clone, Copy)]
pub(crate) struct Hasher(u64);

impl Hasher {
    pub(crate) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    #[inline]
    #[must_use]
    pub(crate) const fn add(self, word: u64) -> Self {
        Self((self.0.rotate_left(5) ^ word).wrapping_mul(0x51_7C_C1_B7_27_22_0A_95))
    }

    #[inline]
    pub(crate) const fn finish(self) -> u64 {
        // The finaliser of MurmurHash3, so that every output bit depends on every input bit.
        let mut h = self.0;
        h ^= h >> 33;
        h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        h ^= h >> 33;
        h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        h ^ (h >> 33)
    }
}

/// [`Hasher`] behind the standard hashing interface, for the solver's hash maps.
#[derive(Clone, Copy)]
pub(crate) struct FastHasher(Hasher);

impl Default for FastHasher {
    fn default() -> Self {
        Self(Hasher::new(0x6861_7368))
    }
}

impl std::hash::Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0.finish()
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut word = [0u8; 8];
            word[..chunk.len()].copy_from_slice(chunk);
            self.0 = self.0.add(u64::from_le_bytes(word));
        }
    }

    fn write_u8(&mut self, i: u8) {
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

pub(crate) type FastBuild = std::hash::BuildHasherDefault<FastHasher>;
