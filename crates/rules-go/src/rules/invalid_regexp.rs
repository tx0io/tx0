use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called};

/// `regexp.MustCompile("(?<=id=)\\d+")`: Go's regular expressions use the RE2 syntax,
/// which has no lookaround and no backreferences, and rejects patterns other engines
/// accept. `MustCompile` then panics when the package is initialized, and `Compile`
/// returns an error on every call.
///
/// The pattern must be a constant string of the file given to `Compile`, `MustCompile`,
/// `CompilePOSIX`, `MustCompilePOSIX`, `Match` or `MatchString` of `regexp`, resolved
/// through the imports. Reported are only problems that RE2 always rejects: unbalanced
/// parentheses, an unterminated character class, a repetition with nothing to repeat or
/// applied to another repetition, a repetition count above 1000 or with its bounds
/// reversed, a range in a class whose ends are reversed, lookaround groups, and the
/// escapes `\1` to `\9` and letters that RE2 does not define, such as `\Z` or `\h`.
pub(crate) struct InvalidRegexp(RuleInfo);

impl InvalidRegexp {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-regexp",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a constant regular expression is not valid in Go's syntax",
        ))
    }
}

impl Default for InvalidRegexp {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: [&[u8]; 6] =
    [b"Compile", b"MustCompile", b"CompilePOSIX", b"MustCompilePOSIX", b"Match", b"MatchString"];

impl Rule for InvalidRegexp {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["regexp"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"regexp") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"regexp", function)) = called(&scopes, call) else { continue };
            if !FUNCTIONS.contains(&function) {
                continue;
            }
            let Some(pattern) = arguments(call).first().copied() else { continue };
            let Some(value) = scopes.constant_string(pattern) else { continue };
            let Some(problem) = problem(&value) else { continue };
            cx.report(pattern, format!("this regular expression is not valid in Go: {problem}"))
                .note("Go's `regexp` follows the RE2 syntax")
                .emit();
        }
    }
}

/// Letters that RE2 defines after a backslash.
const ESCAPES: &[u8] = b"afnrtvdDsSwWbBAzpPQEx";

/// The first problem RE2 is sure to reject in a pattern, if any.
/// The first problem RE2 is sure to reject in a pattern, if any.
pub(crate) fn problem(pattern: &[u8]) -> Option<&'static str> {
    let mut depth = 0usize;
    // Whether the previous item can be repeated, whether it is a repetition, and whether
    // that repetition may still be made lazy with `?`.
    let (mut repeatable, mut repeated, mut lazy) = (false, false, false);
    let mut i = 0;
    while i < pattern.len() {
        let c = pattern[i];
        // Most items are atoms that can be repeated; those that are not say so below.
        let mut atom = true;
        match c {
            b'\\' => match escape(pattern, i) {
                Ok(next) => i = next - 1,
                Err(problem) => return Some(problem),
            },
            b'[' => match class_end(pattern, i) {
                None => return Some("a character class is not closed"),
                Some(usize::MAX) => return Some("a range in a character class has its ends reversed"),
                Some(end) => i = end - 1,
            },
            b'(' => {
                let rest = &pattern[i + 1..];
                if [&b"?="[..], b"?!", b"?<=", b"?<!"].iter().any(|p| rest.starts_with(p)) {
                    return Some("lookaround is not supported");
                }
                atom = false;
                if rest.starts_with(b"?") {
                    // Flags `(?i)`, a group with flags `(?i:` or a named group `(?P<n>`.
                    let Some(end) = rest.iter().position(|&b| b == b')' || b == b':' || b == b'>') else {
                        return Some("a group is not closed");
                    };
                    i += end + 1;
                    depth += usize::from(rest[end] != b')');
                } else {
                    depth += 1;
                }
            }
            b')' => {
                if depth == 0 {
                    return Some("a `)` without a matching `(`");
                }
                depth -= 1;
            }
            b'|' => atom = false,
            b'*' | b'+' | b'?' | b'{' => {
                let count = if c == b'{' { count_at(pattern, i) } else { Some((0, None, 1)) };
                if let Some((min, max, len)) = count {
                    if repeated && c == b'?' && lazy {
                        // The `?` of a lazy repetition such as `*?`.
                        lazy = false;
                        i += 1;
                        continue;
                    }
                    if min > 1000 || max.is_some_and(|m| m > 1000) {
                        return Some("a repetition count is above 1000");
                    }
                    if max.is_some_and(|m| m < min) {
                        return Some("a repetition count has its bounds reversed");
                    }
                    if repeated {
                        return Some("a repetition is applied to another repetition");
                    }
                    if !repeatable {
                        return Some("a repetition has nothing to repeat");
                    }
                    (repeated, lazy) = (true, true);
                    i += len;
                    continue;
                }
                // Otherwise a literal brace.
            }
            _ => {}
        }
        repeatable = atom;
        (repeated, lazy) = (false, false);
        i += 1;
    }
    (depth > 0).then_some("a `(` without a matching `)`")
}

/// The index after the escape that starts at `at`, or the problem with it.
fn escape(pattern: &[u8], at: usize) -> Result<usize, &'static str> {
    let Some(&next) = pattern.get(at + 1) else { return Err("the pattern ends in a backslash") };
    let mut i = at + 2;
    if next == b'Q' {
        // Everything up to `\E` is literal.
        let rest = &pattern[i..];
        return Ok(i + rest.windows(2).position(|w| w == b"\\E").map_or(rest.len(), |p| p + 2));
    }
    if (b'1'..=b'9').contains(&next) && !pattern.get(i).is_some_and(u8::is_ascii_digit) {
        return Err("backreferences are not supported");
    }
    if next.is_ascii_alphabetic() && !ESCAPES.contains(&next) {
        return Err("an escape that the syntax does not define");
    }
    let braced = pattern.get(i) == Some(&b'{');
    if (next == b'p' || next == b'P' || next == b'x') && braced {
        i += pattern[i..].iter().position(|&b| b == b'}').map_or(pattern.len() - i, |p| p + 1);
    } else if next == b'p' || next == b'P' {
        i += 1;
    }
    Ok(i)
}

/// A repetition count `{n}`, `{n,}` or `{n,m}` at `at`, as its bounds and length, or
/// `None` if the brace there does not start one.
fn count_at(pattern: &[u8], at: usize) -> Option<(u64, Option<u64>, usize)> {
    let close = at + pattern[at..].iter().position(|&b| b == b'}')?;
    let inside = &pattern[at + 1..close];
    let number = |digits: &[u8]| -> Option<u64> {
        (!digits.is_empty() && digits.len() < 9 && digits.iter().all(u8::is_ascii_digit))
            .then(|| digits.iter().fold(0, |n, d| n * 10 + u64::from(d - b'0')))
    };
    let (min, max) = match inside.iter().position(|&b| b == b',') {
        None => number(inside).map(|n| (n, Some(n)))?,
        Some(comma) => {
            let min = number(&inside[..comma])?;
            let rest = &inside[comma + 1..];
            if rest.is_empty() { (min, None) } else { (min, Some(number(rest)?)) }
        }
    };
    Some((min, max, close - at + 1))
}

/// The index after the character class that starts at `at`, `usize::MAX` if a range in it
/// is reversed, or `None` if it does not end.
fn class_end(pattern: &[u8], at: usize) -> Option<usize> {
    let mut i = at + 1;
    if pattern.get(i) == Some(&b'^') {
        i += 1;
    }
    // A `]` right at the start is a literal.
    let mut first = true;
    let mut previous: Option<u8> = None;
    while i < pattern.len() {
        let c = pattern[i];
        match c {
            b']' if !first => return Some(i + 1),
            b'[' if pattern.get(i + 1) == Some(&b':') => {
                let end = pattern[i + 2..].windows(2).position(|w| w == b":]")?;
                i += end + 4;
                previous = None;
            }
            b'\\' => {
                let next = *pattern.get(i + 1)?;
                previous = (!next.is_ascii_alphanumeric()).then_some(next);
                i += 2;
            }
            b'-' if previous.is_some()
                && pattern.get(i + 1).is_some_and(|&n| n != b']' && n != b'\\' && n != b'[') =>
            {
                let (low, high) = (previous.unwrap_or_default(), pattern[i + 1]);
                if high < low && high.is_ascii() && low.is_ascii() {
                    return Some(usize::MAX);
                }
                previous = None;
                i += 2;
            }
            _ => {
                previous = Some(c);
                i += 1;
            }
        }
        first = false;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::problem;

    #[test]
    fn problems() {
        let valid: [&[u8]; 16] = [
            b"a*?b",
            b"^[a-z]+$",
            b"[]a]",
            b"[^]a]",
            b"x{2,3}",
            b"x{2,}",
            b"a{,3}",
            b"(?P<name>a)",
            b"(?i)abc",
            b"(?:a|b)+",
            b"\\Q*+?\\E",
            b"\\p{Greek}+",
            b"[[:alpha:]-]",
            b"\\x{41}*",
            b"\\.\\-\\$",
            b"a+?|b??",
        ];
        for pattern in valid {
            assert_eq!(problem(pattern), None, "{}", String::from_utf8_lossy(pattern));
        }
        let invalid: [&[u8]; 12] = [
            b"(a", b"a)", b"[a", b"*a", b"a**", b"a{2}{3}", b"a{1001}", b"a{3,2}", b"[z-a]", b"(?=a)",
            b"(a)\\1", b"\\Z",
        ];
        for pattern in invalid {
            assert!(problem(pattern).is_some(), "{}", String::from_utf8_lossy(pattern));
        }
    }
}
