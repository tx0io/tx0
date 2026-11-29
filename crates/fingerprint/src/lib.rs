//! Stable fingerprints for content and values.
//!
//! A fingerprint is a 256-bit BLAKE3 hash computed in a named domain, so equal bytes in
//! different roles never share a fingerprint. Values are hashed through [`StableHash`],
//! whose encoding is fixed: little-endian integers, length-prefixed sequences, no
//! platform-dependent sizes and no unordered collections. A fingerprint therefore depends
//! only on the value, never on the machine, the process or the order of insertion.

pub mod varint;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

/// A 256-bit fingerprint.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fingerprint([u8; 32]);

impl Fingerprint {
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Fingerprint of raw bytes in `domain`.
    #[must_use]
    pub fn of_bytes(domain: &str, bytes: &[u8]) -> Self {
        let mut hasher = StableHasher::new(domain);
        hasher.write_raw(bytes);
        hasher.finish()
    }

    /// Fingerprint of a value in `domain`.
    #[must_use]
    pub fn of<T: StableHash + ?Sized>(domain: &str, value: &T) -> Self {
        let mut hasher = StableHasher::new(domain);
        value.stable_hash(&mut hasher);
        hasher.finish()
    }

    /// Lowercase hexadecimal, 64 characters.
    #[must_use]
    pub fn to_hex(&self) -> String {
        self.hex_into(&mut [0; 64]).to_owned()
    }

    /// [`Fingerprint::to_hex`] written into `buffer`, for callers that write many
    /// fingerprints and need not allocate for each.
    pub fn hex_into<'b>(&self, buffer: &'b mut [u8; 64]) -> &'b str {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        for (i, byte) in self.0.iter().enumerate() {
            buffer[2 * i] = DIGITS[usize::from(byte >> 4)];
            buffer[2 * i + 1] = DIGITS[usize::from(byte & 0x0f)];
        }
        std::str::from_utf8(buffer).unwrap_or_default()
    }

    /// Parses the output of [`Fingerprint::to_hex`]. Uppercase is rejected, so every
    /// fingerprint has exactly one textual form.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let text = text.as_bytes();
        if text.len() != 64 {
            return None;
        }
        let mut out = [0u8; 32];
        let (pairs, _) = text.as_chunks::<2>();
        for (byte, [high, low]) in out.iter_mut().zip(pairs) {
            *byte = (nibble(*high)? << 4) | nibble(*low)?;
        }
        Some(Self(out))
    }
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Debug for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Fingerprint({})", &self.to_hex()[..12])
    }
}

/// Incremental hasher with a fixed encoding. A clone continues from the same state.
#[derive(Clone)]
pub struct StableHasher(blake3::Hasher);

/// A domain of fingerprints whose hasher is derived once and cloned for each use.
///
/// Deriving a hasher from its domain costs as much as hashing a short value, and many
/// fingerprints (cache keys, dependency prints, summary prints) are short and taken once
/// per file or per dependency. `Domain::hasher` gives the same hasher as
/// [`StableHasher::new`] with the same name, so the fingerprints are unchanged.
#[derive(Debug)]
pub struct Domain {
    name: &'static str,
    base: OnceLock<StableHasher>,
}

impl Domain {
    #[must_use]
    pub const fn new(name: &'static str) -> Self {
        Self { name, base: OnceLock::new() }
    }

    /// A hasher of this domain with nothing written to it.
    #[must_use]
    pub fn hasher(&self) -> StableHasher {
        self.base.get_or_init(|| StableHasher::new(self.name)).clone()
    }
}

impl StableHasher {
    #[must_use]
    pub fn new(domain: &str) -> Self {
        Self(blake3::Hasher::new_derive_key(domain))
    }

    /// Appends bytes without a length prefix. Callers are responsible for keeping the
    /// encoding unambiguous.
    pub fn write_raw(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    pub fn write<T: StableHash + ?Sized>(&mut self, value: &T) {
        value.stable_hash(self);
    }

    #[must_use]
    pub fn finish(&self) -> Fingerprint {
        Fingerprint(*self.0.finalize().as_bytes())
    }
}

impl fmt::Debug for StableHasher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StableHasher")
    }
}

/// A value with a fixed, platform-independent encoding for hashing.
///
/// Implementations must be injective for values that compare unequal, which in practice
/// means: length-prefix every variable-sized part and tag every variant. There is
/// deliberately no implementation for `HashMap` or `HashSet`, whose iteration order is
/// not stable.
pub trait StableHash {
    fn stable_hash(&self, hasher: &mut StableHasher);
}

macro_rules! fixed_width {
    ($($t:ty),*) => {$(
        impl StableHash for $t {
            fn stable_hash(&self, hasher: &mut StableHasher) {
                hasher.write_raw(&self.to_le_bytes());
            }
        }
    )*};
}

fixed_width!(u8, u16, u32, u64, u128, i8, i16, i32, i64, i128);

impl StableHash for usize {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        (*self as u64).stable_hash(hasher);
    }
}

impl StableHash for isize {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        (*self as i64).stable_hash(hasher);
    }
}

impl StableHash for bool {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        u8::from(*self).stable_hash(hasher);
    }
}

impl StableHash for char {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        u32::from(*self).stable_hash(hasher);
    }
}

impl StableHash for () {
    fn stable_hash(&self, _: &mut StableHasher) {}
}

impl StableHash for str {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        self.len().stable_hash(hasher);
        hasher.write_raw(self.as_bytes());
    }
}

impl StableHash for String {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        self.as_str().stable_hash(hasher);
    }
}

impl StableHash for Fingerprint {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        hasher.write_raw(&self.0);
    }
}

impl<T: StableHash> StableHash for [T] {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        self.len().stable_hash(hasher);
        for item in self {
            item.stable_hash(hasher);
        }
    }
}

impl<T: StableHash, const N: usize> StableHash for [T; N] {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        for item in self {
            item.stable_hash(hasher);
        }
    }
}

impl<T: StableHash> StableHash for Vec<T> {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        self.as_slice().stable_hash(hasher);
    }
}

impl<T: StableHash> StableHash for Option<T> {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        match self {
            None => 0u8.stable_hash(hasher),
            Some(value) => {
                1u8.stable_hash(hasher);
                value.stable_hash(hasher);
            }
        }
    }
}

impl<T: StableHash, E: StableHash> StableHash for Result<T, E> {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        match self {
            Ok(value) => {
                0u8.stable_hash(hasher);
                value.stable_hash(hasher);
            }
            Err(error) => {
                1u8.stable_hash(hasher);
                error.stable_hash(hasher);
            }
        }
    }
}

impl<K: StableHash, V: StableHash> StableHash for BTreeMap<K, V> {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        self.len().stable_hash(hasher);
        for (key, value) in self {
            key.stable_hash(hasher);
            value.stable_hash(hasher);
        }
    }
}

impl<T: StableHash> StableHash for BTreeSet<T> {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        self.len().stable_hash(hasher);
        for item in self {
            item.stable_hash(hasher);
        }
    }
}

impl<T: StableHash + ?Sized> StableHash for &T {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        (**self).stable_hash(hasher);
    }
}

impl<T: StableHash + ?Sized> StableHash for Box<T> {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        (**self).stable_hash(hasher);
    }
}

impl<T: StableHash + ?Sized> StableHash for Rc<T> {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        (**self).stable_hash(hasher);
    }
}

impl<T: StableHash + ?Sized> StableHash for Arc<T> {
    fn stable_hash(&self, hasher: &mut StableHasher) {
        (**self).stable_hash(hasher);
    }
}

macro_rules! tuple {
    ($($name:ident),+) => {
        impl<$($name: StableHash),+> StableHash for ($($name,)+) {
            #[allow(non_snake_case)]
            fn stable_hash(&self, hasher: &mut StableHasher) {
                let ($($name,)+) = self;
                $($name.stable_hash(hasher);)+
            }
        }
    };
}

tuple!(A);
tuple!(A, B);
tuple!(A, B, C);
tuple!(A, B, C, D);
tuple!(A, B, C, D, E);
tuple!(A, B, C, D, E, F);
