//! Short ids that name a finding on the command line and in tool calls.
//!
//! An id is a prefix of a fingerprint of the finding's path and identity. The identity
//! leaves out line numbers and formatting, so the id survives edits elsewhere in the file;
//! the path makes it unique across files, where the same code can occur twice. Ids are 8
//! hexadecimal digits. Only findings whose prefixes collide get longer ones, so a collision
//! never changes the ids of other findings.

use std::fmt;

use tx0_fingerprint::Fingerprint;

use crate::Finding;

/// The shortest length of an id.
pub const ID_LENGTH: usize = 8;

/// The shortest prefix accepted as input.
pub const MIN_PREFIX: usize = 4;

/// The full fingerprint an id is a prefix of.
#[must_use]
pub fn finding_fingerprint(path: &str, identity: Fingerprint) -> Fingerprint {
    Fingerprint::of("tx0 finding id v1", &(path, identity))
}

/// The ids of `findings`, in the same order. Each is [`ID_LENGTH`] digits long, or longer
/// where that is needed to tell it from another finding of the same slice.
#[must_use]
pub fn finding_ids(findings: &[Finding]) -> Vec<String> {
    let full: Vec<Fingerprint> = findings.iter().map(|f| finding_fingerprint(&f.path, f.identity)).collect();
    // Bytes sort as their hexadecimal digits do, and digits are compared as nibbles, so
    // only the digits that end up in the ids are written.
    let mut order: Vec<usize> = (0..full.len()).collect();
    order.sort_by(|&a, &b| full[a].cmp(&full[b]));
    let digits = |f: &Fingerprint| f.as_bytes().len() * 2;
    let common = |a: &Fingerprint, b: &Fingerprint| {
        let (a, b) = (a.as_bytes(), b.as_bytes());
        let bytes = a.iter().zip(b).take_while(|(x, y)| x == y).count();
        match (a.get(bytes), b.get(bytes)) {
            (Some(x), Some(y)) if x >> 4 == y >> 4 => 2 * bytes + 1,
            _ => 2 * bytes,
        }
    };
    let mut lengths = vec![ID_LENGTH; full.len()];
    for pair in order.windows(2) {
        let shared = common(&full[pair[0]], &full[pair[1]]);
        for &i in pair {
            lengths[i] = lengths[i].max((shared + 1).min(digits(&full[i])));
        }
    }
    full.iter().zip(lengths).map(|(fingerprint, length)| hex_prefix(fingerprint, length)).collect()
}

/// The first `length` hexadecimal digits of a fingerprint.
fn hex_prefix(fingerprint: &Fingerprint, length: usize) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(length);
    for (i, byte) in fingerprint.as_bytes().iter().enumerate().take(length.div_ceil(2)) {
        out.push(char::from(DIGITS[usize::from(byte >> 4)]));
        if 2 * i + 1 < length {
            out.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
        }
    }
    out
}

/// Why an id given as input names no single finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdError {
    /// Not hexadecimal digits, or shorter than [`MIN_PREFIX`].
    Malformed(String),
    NotFound(String),
    /// The prefix matches several findings; their ids are given.
    Ambiguous(String, Vec<String>),
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(id) => write!(
                f,
                "`{id}` is not a finding id; ids are hexadecimal, such as the 8 digits `tx0 check` prints"
            ),
            Self::NotFound(id) => {
                write!(f, "no current finding has the id `{id}`; run `tx0 check` to see the current ids")
            }
            Self::Ambiguous(id, ids) => write!(f, "`{id}` matches several findings: {}", ids.join(", ")),
        }
    }
}

impl std::error::Error for IdError {}

/// The position in `ids` of the one id that starts with `prefix`.
///
/// # Errors
///
/// If the prefix is malformed, matches no id, or matches more than one.
pub fn resolve_id(prefix: &str, ids: &[String]) -> Result<usize, IdError> {
    let prefix = prefix.trim();
    let well_formed = prefix.len() >= MIN_PREFIX && prefix.bytes().all(|b| b.is_ascii_hexdigit());
    if !well_formed {
        return Err(IdError::Malformed(prefix.to_owned()));
    }
    let wanted = prefix.to_ascii_lowercase();
    // An id that is the whole input wins over longer ids it is a prefix of.
    if let Some(exact) = ids.iter().position(|id| *id == wanted) {
        return Ok(exact);
    }
    let matching: Vec<usize> = (0..ids.len()).filter(|&i| ids[i].starts_with(&wanted)).collect();
    match matching.as_slice() {
        [] => Err(IdError::NotFound(prefix.to_owned())),
        [one] => Ok(*one),
        many => Err(IdError::Ambiguous(prefix.to_owned(), many.iter().map(|&i| ids[i].clone()).collect())),
    }
}
