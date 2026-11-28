use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CHAR_LITERAL, LITERAL, STRING_LITERAL};

/// An octal escape takes up to three digits, so `"\0123"` is the character 012 followed by
/// `3`, and `"\08"` is the character 0 followed by `8`. A reader cannot tell whether that
/// was meant, and the author often did not mean it.
///
/// Reported is a string or character literal where an octal escape is directly followed by
/// a digit.
pub(crate) struct OctalEscapeBeforeDigit(RuleInfo);

impl OctalEscapeBeforeDigit {
    pub(crate) fn new() -> Self {
        Self(info(
            "octal-escape-ambiguous-end",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an octal escape in a literal is followed by a digit, so it is unclear where the escape ends",
        ))
    }
}

impl Default for OctalEscapeBeforeDigit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OctalEscapeBeforeDigit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if token.kind() != STRING_LITERAL && token.kind() != CHAR_LITERAL {
                continue;
            }
            if token.text().contains(&b'\\') && octal_then_digit(token.text()) {
                found.push(literal);
            }
        }
        for literal in found {
            cx.report(literal, "an octal escape in this literal runs into the digit after it").emit();
        }
    }
}

/// Whether an octal escape, as Java reads it, is followed by a decimal digit.
fn octal_then_digit(text: &[u8]) -> bool {
    let mut i = 0;
    while i < text.len() {
        if text[i] != b'\\' {
            i += 1;
            continue;
        }
        let Some(&first) = text.get(i + 1) else { return false };
        if !(b'0'..=b'7').contains(&first) {
            i += 2;
            continue;
        }
        let max = if first <= b'3' { 3 } else { 2 };
        let digits = text[i + 1..].iter().take(max).take_while(|b| (b'0'..=b'7').contains(*b)).count();
        let after = i + 1 + digits;
        if text.get(after).is_some_and(u8::is_ascii_digit) {
            return true;
        }
        i = after;
    }
    false
}
