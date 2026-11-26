use std::fmt;

use crate::SyntaxKind;

/// A set of token kinds, for FIRST, FOLLOW and recovery sets.
///
/// Membership is one bit test. Token kinds must be below 256, which leaves room for about
/// 190 token kinds per language after the shared ones; node kinds may be numbered higher.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct TokenSet([u64; 4]);

impl TokenSet {
    pub const EMPTY: Self = Self([0; 4]);

    /// # Panics
    ///
    /// At compile time, if a kind is 256 or higher.
    #[must_use]
    pub const fn new(kinds: &[SyntaxKind]) -> Self {
        let mut bits = [0u64; 4];
        let mut i = 0;
        while i < kinds.len() {
            let raw = kinds[i].raw();
            assert!(raw < 256, "token kinds in a TokenSet must be below 256");
            bits[(raw / 64) as usize] |= 1 << (raw % 64);
            i += 1;
        }
        Self(bits)
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        let (a, b) = (self.0, other.0);
        Self([a[0] | b[0], a[1] | b[1], a[2] | b[2], a[3] | b[3]])
    }

    #[must_use]
    pub const fn contains(self, kind: SyntaxKind) -> bool {
        let raw = kind.raw();
        raw < 256 && self.0[(raw / 64) as usize] & (1 << (raw % 64)) != 0
    }
}

impl fmt::Debug for TokenSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kinds = (0..256u16).filter(|&raw| self.contains(SyntaxKind::new(raw)));
        f.debug_set().entries(kinds).finish()
    }
}
