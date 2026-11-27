//! Short ids that name a finding on the command line and in tool calls.
//!
//! An id is written in Crockford's base32 (`0-9 A-Z` without `I L O U`): 8 symbols taken from
//! a fingerprint of the finding's identity, then one check symbol, such as `7KQ3M9XPR`. The
//! identity leaves out line numbers, formatting and the path, so the id survives edits
//! elsewhere in the file, reformatting, moving the code and renaming the file.
//!
//! The path is used only where it has to be: when findings in several files have the same
//! identity (the same code with the same problem), each of them gets symbols from a
//! fingerprint of identity and path after the 8 shared ones. Ids whose first 8 symbols collide
//! by chance are lengthened in the same way as git abbreviates object ids, so a collision
//! never changes the ids of other findings.
//!
//! The check symbol makes every id a codeword of a linear code over GF(32): the symbols
//! `s_0 .. s_n`, read as elements of GF(32) = GF(2)\[x\]/(x⁵ + x² + 1), satisfy
//! `Σ s_i·α^(n-i) = 0` with `α = x`. Every coefficient is a nonzero power of `α`, and `α` has
//! order 31, so a single wrong symbol and the swap of two different symbols fewer than 31
//! places apart (adjacent ones included) always break the equation. A whole id that does not
//! satisfy it is rejected as mistyped instead of being looked up.

use std::fmt;

use tx0_fingerprint::Fingerprint;

use crate::Finding;

/// The symbols of Crockford's base32, in the order of their values.
pub const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The symbols of an id before its check symbol, unless collisions make it longer.
pub const BODY_LENGTH: usize = 8;

/// The shortest length of an id, check symbol included.
pub const ID_LENGTH: usize = BODY_LENGTH + 1;

/// The shortest prefix accepted as input.
pub const MIN_PREFIX: usize = 4;

/// The domain of the fingerprint of an identity that ids are taken from.
const ID_DOMAIN: &str = "tx0 finding id v2";

/// The domain of the fingerprint that tells apart findings with the same identity.
const PATH_DOMAIN: &str = "tx0 finding id v2 path";

/// Symbols in a fingerprint: 5 bits each, 255 of the 256 bits.
const SYMBOLS: usize = 51;

/// The longest id body: 8 shared symbols, then a whole fingerprint of identity and path.
const LONGEST: usize = BODY_LENGTH + SYMBOLS;

/// The fingerprint of an identity whose symbols start a finding's id.
#[must_use]
pub fn id_hash(identity: Fingerprint) -> Fingerprint {
    Fingerprint::of(ID_DOMAIN, &identity)
}

/// The ids of `findings`, in the same order. Each is [`ID_LENGTH`] symbols long, or longer
/// where that is needed to tell it from another finding of the same slice.
#[must_use]
pub fn finding_ids(findings: &[Finding]) -> Vec<String> {
    let hashes: Vec<Fingerprint> = findings.iter().map(|f| id_hash(f.identity)).collect();
    let paths: Vec<&str> = findings.iter().map(|f| f.path.as_str()).collect();
    ids_of_hashes(&hashes, &paths)
}

/// The ids of findings given by the [`id_hash`] of their identity and their path, in the
/// same order. [`finding_ids`] is this function applied to findings; it is public so that
/// collisions, which take 2⁴⁰ tries to find, can be tested.
///
/// # Panics
///
/// If the slices differ in length.
#[must_use]
pub fn ids_of_hashes(hashes: &[Fingerprint], paths: &[&str]) -> Vec<String> {
    assert_eq!(hashes.len(), paths.len(), "a path for every hash");
    let n = hashes.len();
    let mut streams: Vec<([u8; LONGEST], usize)> =
        hashes.iter().map(|h| (pad(&symbols(h)), SYMBOLS)).collect();

    // Findings with the same identity share the first symbols and continue with a fingerprint
    // of identity and path. Equal paths, which no language pack produces, are told apart by
    // their order in the slice.
    let mut by_hash: Vec<usize> = (0..n).collect();
    by_hash.sort_by(|&a, &b| (hashes[a], paths[a], a).cmp(&(hashes[b], paths[b], b)));
    let mut start = 0;
    while start < n {
        let end =
            start + by_hash[start..].iter().take_while(|&&i| hashes[i] == hashes[by_hash[start]]).count();
        if end - start > 1 {
            let mut rank = 0u32;
            for k in start..end {
                let i = by_hash[k];
                rank = if k > start && paths[by_hash[k - 1]] == paths[i] { rank + 1 } else { 0 };
                let salt = symbols(&Fingerprint::of(PATH_DOMAIN, &(hashes[i], paths[i], rank)));
                let stream = &mut streams[i];
                stream.0[BODY_LENGTH..].copy_from_slice(&salt);
                stream.1 = LONGEST;
            }
        }
        start = end;
    }

    // Each id is the shortest prefix of its stream that no other stream starts with.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| streams[a].0[..streams[a].1].cmp(&streams[b].0[..streams[b].1]));
    let mut lengths = vec![BODY_LENGTH; n];
    for pair in order.windows(2) {
        let (a, b) = (&streams[pair[0]], &streams[pair[1]]);
        let shared = a.0[..a.1].iter().zip(&b.0[..b.1]).take_while(|(x, y)| x == y).count();
        for &i in pair {
            lengths[i] = lengths[i].max((shared + 1).min(streams[i].1));
        }
    }
    streams.iter().zip(lengths).map(|((stream, _), length)| encode(&stream[..length])).collect()
}

fn pad(symbols: &[u8; SYMBOLS]) -> [u8; LONGEST] {
    let mut out = [0; LONGEST];
    out[..SYMBOLS].copy_from_slice(symbols);
    out
}

/// The 5-bit symbols of a fingerprint, from its first bit on.
fn symbols(fingerprint: &Fingerprint) -> [u8; SYMBOLS] {
    let bytes = fingerprint.as_bytes();
    let mut out = [0; SYMBOLS];
    let (mut buffer, mut bits, mut next) = (0u16, 0, 0);
    for symbol in &mut out {
        if bits < 5 {
            buffer = (buffer << 8) | u16::from(bytes[next]);
            next += 1;
            bits += 8;
        }
        bits -= 5;
        *symbol = ((buffer >> bits) & 0x1f) as u8;
    }
    out
}

/// `value · α` in GF(32), with `α = x` and the primitive polynomial x⁵ + x² + 1.
const fn times_alpha(value: u8) -> u8 {
    let shifted = value << 1;
    if shifted & 0x20 == 0 { shifted } else { shifted ^ 0b10_0101 }
}

/// The check symbol of `body`: the value that makes `Σ s_i·α^(n-i)` over body and check zero.
fn check(body: &[u8]) -> u8 {
    times_alpha(body.iter().fold(0, |sum, &symbol| times_alpha(sum) ^ symbol))
}

/// The id of a body of symbols: their letters and the check symbol.
fn encode(body: &[u8]) -> String {
    let mut out = String::with_capacity(body.len() + 1);
    for &symbol in body.iter().chain(std::iter::once(&check(body))) {
        out.push(char::from(ALPHABET[usize::from(symbol)]));
    }
    out
}

/// The value of an input symbol: case is ignored, `I` and `L` read as `1`, `O` as `0`.
fn value(c: char) -> Option<u8> {
    let c = match c.to_ascii_uppercase() {
        'I' | 'L' => '1',
        'O' => '0',
        c => c,
    };
    ALPHABET.iter().position(|&a| char::from(a) == c).and_then(|v| u8::try_from(v).ok())
}

/// The symbols of an input, with hyphens left out, or `None` if it has other characters.
fn parse(input: &str) -> Option<Vec<u8>> {
    input.chars().filter(|&c| c != '-').map(value).collect()
}

/// Whether `text` is a whole id: [`ID_LENGTH`] or more symbols that end in their check symbol.
#[must_use]
pub fn is_well_formed(text: &str) -> bool {
    parse(text).is_some_and(|symbols| match symbols.split_last() {
        Some((last, body)) if body.len() >= BODY_LENGTH => check(body) == *last,
        _ => false,
    })
}

/// Why an id given as input names no single finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdError {
    /// Not base32 symbols, or shorter than [`MIN_PREFIX`].
    Malformed(String),
    /// A whole id whose check symbol does not match: a symbol is wrong or two are swapped.
    Mistyped(String),
    NotFound(String),
    /// The prefix matches several findings; their ids are given.
    Ambiguous(String, Vec<String>),
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(id) => write!(
                f,
                "`{id}` is not a finding id; ids are {ID_LENGTH} letters and digits such as `7KQ3M9XPR`, as `tx0 check` prints them, or a prefix of at least {MIN_PREFIX}"
            ),
            Self::Mistyped(id) => write!(
                f,
                "`{id}` is not a finding id: its last symbol is a check symbol and does not match, so a symbol is probably mistyped or two are swapped; copy the id as `tx0 check` prints it, or give its first {MIN_PREFIX} to {BODY_LENGTH} symbols"
            ),
            Self::NotFound(id) => {
                write!(f, "no current finding has the id `{id}`; run `tx0 check` to see the current ids")
            }
            Self::Ambiguous(id, ids) => write!(f, "`{id}` matches several findings: {}", ids.join(", ")),
        }
    }
}

impl std::error::Error for IdError {}

/// The position in `ids` of the one id that `input` names.
///
/// Case and hyphens are ignored, and `I`, `L` and `O` read as `1`, `1` and `0`. An input of
/// up to [`BODY_LENGTH`] symbols is a prefix, as in git. A longer one is a whole id and must end
/// in its check symbol; if it names no current id, its body is taken as a prefix, so the id a
/// finding had before a copy of it appeared in another file names both copies.
///
/// # Errors
///
/// If the input is malformed or mistyped, matches no id, or matches more than one.
pub fn resolve_id(input: &str, ids: &[String]) -> Result<usize, IdError> {
    let input = input.trim();
    let symbols = match parse(input) {
        Some(symbols) if symbols.len() >= MIN_PREFIX => symbols,
        _ => return Err(IdError::Malformed(input.to_owned())),
    };
    let canonical: String = symbols.iter().map(|&s| char::from(ALPHABET[usize::from(s)])).collect();
    let mut prefix = canonical.as_str();
    if let Some((last, body)) = symbols.split_last()
        && body.len() >= BODY_LENGTH
    {
        if check(body) != *last {
            return Err(IdError::Mistyped(input.to_owned()));
        }
        if let Some(exact) = ids.iter().position(|id| *id == canonical) {
            return Ok(exact);
        }
        prefix = &canonical[..body.len()];
    }
    let matching: Vec<usize> = (0..ids.len()).filter(|&i| body(&ids[i]).starts_with(prefix)).collect();
    match matching.as_slice() {
        [] => Err(IdError::NotFound(input.to_owned())),
        [one] => Ok(*one),
        many => Err(IdError::Ambiguous(input.to_owned(), many.iter().map(|&i| ids[i].clone()).collect())),
    }
}

/// An id without its check symbol.
fn body(id: &str) -> &str {
    id.get(..id.len().saturating_sub(1)).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_has_order_31() {
        let mut power = 1u8;
        for d in 1..31 {
            power = times_alpha(power);
            assert_ne!(power, 1, "α^{d} is 1");
        }
        assert_eq!(times_alpha(power), 1);
    }

    #[test]
    fn symbols_read_the_bits_in_order() {
        let mut bytes = [0u8; 32];
        bytes[0] = 0b0000_1000;
        bytes[1] = 0b1000_0000;
        let s = symbols(&Fingerprint::from_bytes(bytes));
        assert_eq!(&s[..3], &[1, 2, 0]);
        let s = symbols(&Fingerprint::from_bytes([0xff; 32]));
        assert!(s.iter().all(|&v| v == 31));
    }
}
