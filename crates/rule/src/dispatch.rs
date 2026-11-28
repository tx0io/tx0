//! Which rules run on a file, decided by what is in the file rather than by asking every
//! installed rule.
//!
//! A rule says with [`Rule::triggers`](crate::Rule::triggers) what has to be in a file for
//! it to find anything there: nodes of some kinds, some token texts, some substrings of the
//! text, some imports. A [`Plan`] is made once for a list of rules. It keeps, for each node
//! kind, the rules that wait for it, and the needles of all rules once. For a file, the kinds
//! it holds pick the rules out of that table, and the token texts, substrings and imports
//! the file holds are worked out once and only if a picked rule asks for them. A file pays
//! for the rules that can find something in it, not for every rule that is installed.

use tx0_config::{Effective, Level};
use tx0_diagnostics::Severity;
use tx0_syntax::{SyntaxKind, SyntaxTree, TokenId};

use crate::{Imports, KindIndex, Rule};

/// What has to be in a file for a rule to find anything in it. Each kind of condition is
/// met by any one of its entries; a rule runs when every condition it states is met. A rule
/// that states none runs on every file, which is the default.
///
/// The conditions only spare work: a rule must still find exactly what it found without
/// them, so they may say no more than the rule's own code already requires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Triggers {
    kinds: &'static [SyntaxKind],
    tokens: &'static [&'static str],
    text: &'static [&'static str],
    imports: &'static [&'static str],
}

impl Triggers {
    /// No condition: the rule runs on every file.
    pub const ALWAYS: Self = Self { kinds: &[], tokens: &[], text: &[], imports: &[] };

    /// The rule finds something only in a file with a node of one of these kinds.
    #[must_use]
    pub const fn nodes(kinds: &'static [SyntaxKind]) -> Self {
        Self { kinds, ..Self::ALWAYS }
    }

    /// And only in a file with a significant token whose whole text is one of these, such
    /// as the name `make`. Comments and other trivia do not count.
    #[must_use]
    pub const fn tokens(self, tokens: &'static [&'static str]) -> Self {
        Self { tokens, ..self }
    }

    /// And only in a file whose text contains one of these anywhere, as
    /// [`str::contains`] tells.
    #[must_use]
    pub const fn text(self, text: &'static [&'static str]) -> Self {
        Self { text, ..self }
    }

    /// And only in a file that imports one of these, as the pack's
    /// [`LanguagePack::imports`](crate::LanguagePack::imports) tells. A pack that cannot
    /// tell runs the rule on every file.
    #[must_use]
    pub const fn imports(self, imports: &'static [&'static str]) -> Self {
        Self { imports, ..self }
    }

    #[must_use]
    pub const fn is_always(&self) -> bool {
        self.kinds.is_empty() && self.tokens.is_empty() && self.text.is_empty() && self.imports.is_empty()
    }

    #[must_use]
    pub const fn node_kinds(&self) -> &'static [SyntaxKind] {
        self.kinds
    }

    #[must_use]
    pub const fn token_texts(&self) -> &'static [&'static str] {
        self.tokens
    }

    #[must_use]
    pub const fn substrings(&self) -> &'static [&'static str] {
        self.text
    }

    #[must_use]
    pub const fn import_paths(&self) -> &'static [&'static str] {
        self.imports
    }
}

/// The rules of a list that are on, sorted by what can trigger them. Made once for a list
/// of rules, such as the rules a configuration selects for a group of paths, and used for
/// every file the list is run on.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// For each rule of the list, in order: its severity, or `None` when it is off.
    severities: Vec<Option<Severity>>,
    /// The conditions beside node kinds, for each rule of the list.
    rest: Vec<Rest>,
    /// `kind_starts[k]..kind_starts[k + 1]` are the positions in `kind_rules` of the rules
    /// that wait for a node of kind `k`.
    kind_starts: Vec<u32>,
    kind_rules: Vec<u32>,
    /// The rules that are on and wait for no node kind.
    unkinded: Vec<u32>,
    /// The needles of all rules, each once; rules refer to them by position.
    needles: Vec<&'static str>,
    tokens: Vec<u64>,
    imports: Vec<&'static str>,
    words: usize,
}

/// The conditions of a rule beside node kinds, as ranges of the plan's needle lists.
#[derive(Clone, Debug, Default)]
struct Rest {
    text: Vec<u32>,
    tokens: Vec<u32>,
    imports: Vec<u32>,
}

impl Plan {
    #[must_use]
    pub fn new(rules: &[(&dyn Rule, &Effective)]) -> Self {
        let mut plan = Self::default();
        let mut by_kind: Vec<Vec<u32>> = Vec::new();
        for (at, (rule, effective)) in (0u32..).zip(rules) {
            let severity = match effective.level {
                Level::Off => None,
                Level::Note => Some(Severity::Note),
                Level::Warning => Some(Severity::Warning),
                Level::Error => Some(Severity::Error),
            };
            plan.severities.push(severity);
            let triggers = rule.triggers();
            let mut rest = Rest::default();
            if severity.is_some() {
                for needle in triggers.text {
                    rest.text.push(intern(&mut plan.needles, needle));
                }
                for token in triggers.tokens {
                    rest.tokens.push(intern(&mut plan.tokens, &hash(token.as_bytes())));
                }
                for import in triggers.imports {
                    rest.imports.push(intern(&mut plan.imports, import));
                }
                if triggers.kinds.is_empty() {
                    plan.unkinded.push(at);
                }
                for kind in triggers.kinds {
                    let k = usize::from(kind.raw());
                    if by_kind.len() <= k {
                        by_kind.resize_with(k + 1, Vec::new);
                    }
                    if by_kind[k].last() != Some(&at) {
                        by_kind[k].push(at);
                    }
                }
            }
            plan.rest.push(rest);
        }
        plan.kind_starts.push(0);
        for rules in &by_kind {
            plan.kind_rules.extend_from_slice(rules);
            plan.kind_starts.push(u32::try_from(plan.kind_rules.len()).unwrap_or(u32::MAX));
        }
        plan.words = rules.len().div_ceil(64);
        plan
    }

    /// The number of rules in the list the plan was made for.
    #[must_use]
    pub fn len(&self) -> usize {
        self.severities.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.severities.is_empty()
    }

    pub(crate) fn severity(&self, at: usize) -> Option<Severity> {
        self.severities.get(at).copied().flatten()
    }

    pub(crate) fn waits_for_kinds(&self) -> bool {
        !self.kind_rules.is_empty()
    }

    /// The positions of the rules to run on a file, in the order of the list. `kinds` is
    /// the kind index of the file, given when the plan has rules that wait for node kinds.
    pub(crate) fn select(
        &self,
        tree: &SyntaxTree,
        text: &str,
        kinds: Option<&KindIndex>,
        imports: Option<Imports>,
    ) -> Vec<u32> {
        let mut picked = vec![0u64; self.words];
        let mut mark = |at: u32| picked[at as usize / 64] |= 1 << (at % 64);
        for &at in &self.unkinded {
            mark(at);
        }
        if let Some(index) = kinds {
            let present = index.starts.len().saturating_sub(1).min(self.kind_starts.len().saturating_sub(1));
            for k in 0..present {
                if index.starts[k] == index.starts[k + 1] {
                    continue;
                }
                let (start, end) = (self.kind_starts[k] as usize, self.kind_starts[k + 1] as usize);
                for &at in &self.kind_rules[start..end] {
                    mark(at);
                }
            }
        }
        let mut file = File { tree, text, imports, found: Vec::new(), tokens: None, imported: None };
        let mut selected = Vec::new();
        for (w, &word) in picked.iter().enumerate() {
            let mut bits = word;
            while bits != 0 {
                let at = u32::try_from(w * 64).unwrap_or(u32::MAX) + bits.trailing_zeros();
                bits &= bits - 1;
                if self.rest[at as usize].met(self, &mut file) {
                    selected.push(at);
                }
            }
        }
        selected
    }
}

impl Rest {
    fn met(&self, plan: &Plan, file: &mut File<'_>) -> bool {
        (self.text.is_empty() || self.text.iter().any(|&n| file.contains(plan, n)))
            && (self.tokens.is_empty()
                || self.tokens.iter().any(|&t| file.has_token(plan.tokens[t as usize])))
            && (self.imports.is_empty() || self.imports.iter().any(|&i| file.imports(plan, i)))
    }
}

/// What a file holds of the needles of a plan, each worked out the first time a rule asks.
struct File<'a> {
    tree: &'a SyntaxTree,
    text: &'a str,
    imports: Option<Imports>,
    /// For each needle of the plan: unknown, absent or present.
    found: Vec<Option<bool>>,
    tokens: Option<TokenFilter>,
    imported: Option<Vec<Vec<u8>>>,
}

impl File<'_> {
    fn contains(&mut self, plan: &Plan, needle: u32) -> bool {
        if self.found.is_empty() {
            self.found = vec![None; plan.needles.len()];
        }
        let slot = &mut self.found[needle as usize];
        *slot.get_or_insert_with(|| self.text.contains(plan.needles[needle as usize]))
    }

    fn has_token(&mut self, hash: u64) -> bool {
        let tree = self.tree;
        self.tokens.get_or_insert_with(|| TokenFilter::new(tree)).may_contain(hash)
    }

    fn imports(&mut self, plan: &Plan, import: u32) -> bool {
        let (tree, Some(imports)) = (self.tree, self.imports) else { return true };
        let wanted = plan.imports[import as usize].as_bytes();
        self.imported.get_or_insert_with(|| imports(tree)).iter().any(|p| p == wanted)
    }
}

/// The texts of the significant tokens of a file as a Bloom filter: a test may say yes for
/// a text that is not there, which only runs a rule that finds nothing, but never says no
/// for one that is.
struct TokenFilter {
    bits: Vec<u64>,
    mask: u64,
}

impl TokenFilter {
    fn new(tree: &SyntaxTree) -> Self {
        let count = tree.tokens().len();
        // About 16 bits for each token, with two probes, gives under 2 % false positives.
        let size = (count * 16).next_power_of_two().max(64);
        let mut filter = Self { bits: vec![0; size / 64], mask: (size as u64) - 1 };
        let count = u32::try_from(count).unwrap_or(u32::MAX);
        for i in 0..count {
            let (a, b) = filter.probes(hash(tree.token(TokenId(i)).text()));
            filter.bits[(a / 64) as usize] |= 1 << (a % 64);
            filter.bits[(b / 64) as usize] |= 1 << (b % 64);
        }
        filter
    }

    fn probes(&self, hash: u64) -> (u64, u64) {
        (hash & self.mask, hash.rotate_left(32).wrapping_mul(0x9e37_79b9_7f4a_7c15) & self.mask)
    }

    fn may_contain(&self, hash: u64) -> bool {
        let (a, b) = self.probes(hash);
        self.bits[(a / 64) as usize] & (1 << (a % 64)) != 0
            && self.bits[(b / 64) as usize] & (1 << (b % 64)) != 0
    }
}

/// A fast hash of a token text: eight bytes at a time, folded with a multiplication.
fn hash(bytes: &[u8]) -> u64 {
    const K: u64 = 0x5851_f42d_4c95_7f2d;
    let mut h = (bytes.len() as u64).wrapping_mul(K);
    let (chunks, rest) = bytes.as_chunks::<8>();
    for chunk in chunks {
        h = (h ^ u64::from_le_bytes(*chunk)).wrapping_mul(K).rotate_left(29);
    }
    let mut last = [0u8; 8];
    last[..rest.len()].copy_from_slice(rest);
    h = (h ^ u64::from_le_bytes(last)).wrapping_mul(K);
    h ^ (h >> 31)
}

fn intern<T: PartialEq + Clone>(list: &mut Vec<T>, item: &T) -> u32 {
    let at = list.iter().position(|x| x == item).unwrap_or_else(|| {
        list.push(item.clone());
        list.len() - 1
    });
    u32::try_from(at).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::hash;

    #[test]
    fn hash_tells_texts_apart_by_every_byte() {
        let texts: [&[u8]; 6] = [b"", b"a", b"b", b"make", b"makes", b"0123456789abcdef"];
        for (i, a) in texts.iter().enumerate() {
            for b in &texts[i + 1..] {
                assert_ne!(hash(a), hash(b));
            }
        }
    }
}
