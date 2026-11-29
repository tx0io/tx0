use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_python::kind::{FSTRING, FSTRING_MIDDLE, FSTRING_START, STRING, STRING_LIT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxToken;

use super::info;

/// `"\d+"`: a backslash before a character that starts no escape sequence is kept as it
/// is, but Python 3.6 deprecated this, 3.12 turned the warning into a `SyntaxWarning`
/// shown on every import, and a later version will make it an error. Such strings are
/// usually regular expressions or Windows paths that were meant to be raw.
///
/// The fix doubles each such backslash, which keeps the value of the string exactly, and
/// is safe.
pub(crate) struct InvalidEscape(RuleInfo);

impl InvalidEscape {
    pub(crate) fn new() -> Self {
        Self(info(
            "invalid-escape",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a backslash in a string starts no escape sequence",
        ))
    }
}

impl Default for InvalidEscape {
    fn default() -> Self {
        Self::new()
    }
}

/// The offsets, within a token's text, of backslashes that start no escape sequence, given
/// where the body starts and ends and whether the literal is bytes.
fn invalid_backslashes(text: &[u8], start: usize, end: usize, bytes: bool) -> Vec<usize> {
    let mut found = Vec::new();
    let mut at = start;
    while at < end {
        if text[at] != b'\\' {
            at += 1;
            continue;
        }
        let Some(&next) = text.get(at + 1).filter(|_| at + 1 < end) else { break };
        let valid = matches!(
            next,
            b'\n' | b'\r' | b'\\' | b'\'' | b'"' | b'a' | b'b' | b'f' | b'n' | b'r' | b't' | b'v' | b'x'
        ) || (b'0'..=b'7').contains(&next)
            || (!bytes && matches!(next, b'N' | b'u' | b'U'));
        if !valid {
            found.push(at);
        }
        at += 2;
    }
    found
}

/// The prefix of a string token, lowercased, and the offsets of its body.
fn parts(token: &[u8]) -> Option<(Vec<u8>, usize, usize)> {
    let quote_at = token.iter().position(|&b| b == b'\'' || b == b'"')?;
    let prefix = token[..quote_at].to_ascii_lowercase();
    let rest = &token[quote_at..];
    let quote =
        if rest.len() >= 6 && (rest.starts_with(b"'''") || rest.starts_with(b"\"\"\"")) { 3 } else { 1 };
    let end = token.len().checked_sub(quote)?;
    (quote_at + quote <= end).then_some((prefix, quote_at + quote, end))
}

impl Rule for InvalidEscape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[STRING_LIT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(STRING_LIT) {
            let mut bad: Vec<(SyntaxToken<'_>, Vec<usize>)> = Vec::new();
            for token in literal.child_tokens().filter(|t| t.kind() == STRING) {
                let Some((prefix, start, end)) = parts(token.text()) else { continue };
                if prefix.contains(&b'r') {
                    continue;
                }
                let offsets = invalid_backslashes(token.text(), start, end, prefix.contains(&b'b'));
                if !offsets.is_empty() {
                    bad.push((token, offsets));
                }
            }
            for fstring in literal.children().filter(|f| f.kind() == FSTRING) {
                let raw = fstring.child_token(FSTRING_START).is_some_and(|s| {
                    s.text()
                        .iter()
                        .take_while(|b| **b != b'"' && **b != b'\'')
                        .any(|b| b.eq_ignore_ascii_case(&b'r'))
                });
                if raw {
                    continue;
                }
                for middle in fstring.child_tokens().filter(|t| t.kind() == FSTRING_MIDDLE) {
                    let text = middle.text();
                    let offsets = invalid_backslashes(text, 0, text.len(), false);
                    if !offsets.is_empty() {
                        bad.push((middle, offsets));
                    }
                }
            }
            let Some((first_token, first)) = bad.first() else { continue };
            let at = first_token.text_range().start + u32::try_from(first[0]).unwrap_or(0);
            let Some(shown) = first_token.text().get(first[0]..first[0] + 2) else { continue };
            let shown = String::from_utf8_lossy(shown).into_owned();
            let edits: Vec<Edit> = bad
                .iter()
                .flat_map(|(token, offsets)| {
                    let base = token.text_range().start;
                    offsets.iter().map(move |o| {
                        let o = base + u32::try_from(*o).unwrap_or(0);
                        Edit { span: Span::new(o, o), replacement: "\\".to_owned() }
                    })
                })
                .collect();
            cx.report_span(
                Span::new(at, at + 2),
                crate::symbol(literal),
                format!("`{shown}` is not an escape sequence, which Python warns about"),
            )
            .note("write a raw string, or double the backslash")
            .fix(Applicability::Safe, "double the backslashes that start no escape", edits)
            .emit();
        }
    }
}
