//! Interned spellings, and the hash used for maps that are only looked up, never iterated
//! into an output.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// The spelling of a token, interned. Equal spellings have equal symbols within a
/// [`Session`](crate::Session).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Sym(pub(crate) u32);

impl Sym {
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A fast hash for small keys. Maps using it are looked up only; nothing iterates them
/// into an output, so their order does not matter.
#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct FxHasher(u64);

const SEED: u64 = 0x51_7c_c1_b7_27_22_0a_95;

impl FxHasher {
    #[inline]
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(SEED);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let (chunks, rest) = bytes.as_chunks::<8>();
        for chunk in chunks {
            self.add(u64::from_le_bytes(*chunk));
        }
        if !rest.is_empty() {
            let mut word = [0u8; 8];
            word[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(word) ^ (rest.len() as u64) << 59);
        }
    }

    #[inline]
    fn write_u8(&mut self, n: u8) {
        self.add(u64::from(n));
    }

    #[inline]
    fn write_u32(&mut self, n: u32) {
        self.add(u64::from(n));
    }

    #[inline]
    fn write_u64(&mut self, n: u64) {
        self.add(n);
    }

    #[inline]
    fn write_usize(&mut self, n: usize) {
        self.add(n as u64);
    }

    #[inline]
    fn finish(&self) -> u64 {
        // The multiplication only carries upwards; the table takes its index from the low
        // bits, so the well-mixed high bits are moved there.
        self.0.rotate_left(26)
    }
}

pub(crate) type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<FxHasher>>;

/// Spellings by symbol and symbols by spelling.
#[derive(Debug)]
pub(crate) struct Interner {
    map: FxMap<Box<[u8]>, Sym>,
    names: Vec<Box<[u8]>>,
}

impl Interner {
    /// An interner that already holds [`WELL_KNOWN`] and the punctuators, at fixed symbols.
    pub(crate) fn new() -> Self {
        let mut interner = Self { map: FxMap::default(), names: Vec::new() };
        for (i, name) in WELL_KNOWN.iter().enumerate() {
            let sym = interner.intern(name.as_bytes());
            debug_assert_eq!(sym.index(), i);
        }
        interner
    }

    pub(crate) fn intern(&mut self, bytes: &[u8]) -> Sym {
        if let Some(&sym) = self.map.get(bytes) {
            return sym;
        }
        let sym = Sym(u32::try_from(self.names.len()).expect("fewer than 2^32 spellings"));
        let owned: Box<[u8]> = bytes.into();
        self.names.push(owned.clone());
        self.map.insert(owned, sym);
        sym
    }

    pub(crate) fn get(&self, sym: Sym) -> &[u8] {
        &self.names[sym.index()]
    }

    pub(crate) fn len(&self) -> usize {
        self.names.len()
    }
}

macro_rules! well_known {
    ($($name:ident = $text:literal,)*) => {
        /// Spellings interned first, so that their symbols are constants.
        pub(crate) const WELL_KNOWN: &[&str] = &[$($text),*];
        #[allow(dead_code, non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u32)]
        enum WellKnown { $($name),* }
        /// Symbols of [`WELL_KNOWN`].
        pub(crate) mod sym {
            use super::{Sym, WellKnown};
            $(pub(crate) const $name: Sym = Sym(WellKnown::$name as u32);)*
        }
    };
}

well_known! {
    EMPTY = "",
    DEFINED = "defined",
    VA_ARGS = "__VA_ARGS__",
    VA_OPT = "__VA_OPT__",
    PRAGMA_OP = "_Pragma",
    HAS_INCLUDE = "__has_include",
    HAS_INCLUDE_NEXT = "__has_include_next",
    HAS_EMBED = "__has_embed",
    HAS_ATTRIBUTE = "__has_attribute",
    HAS_CPP_ATTRIBUTE = "__has_cpp_attribute",
    HAS_C_ATTRIBUTE = "__has_c_attribute",
    HAS_BUILTIN = "__has_builtin",
    HAS_FEATURE = "__has_feature",
    HAS_EXTENSION = "__has_extension",
    FILE = "__FILE__",
    FILE_NAME = "__FILE_NAME__",
    BASE_FILE = "__BASE_FILE__",
    LINE = "__LINE__",
    COUNTER = "__COUNTER__",
    INCLUDE_LEVEL = "__INCLUDE_LEVEL__",
    DATE = "__DATE__",
    TIME = "__TIME__",
    TIMESTAMP = "__TIMESTAMP__",
    TRUE = "true",
    PRAGMA = "pragma",
    ONCE = "once",
    PUSH_MACRO = "push_macro",
    POP_MACRO = "pop_macro",
    GCC = "GCC",
    POISON = "poison",
    SYSTEM_HEADER = "system_header",
    DEPENDENCY = "dependency",
    WARNING = "warning",
    ERROR = "error",
    HASH = "#",
    COMMA = ",",
}
