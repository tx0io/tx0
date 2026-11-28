use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;
use tx0_java::kind::{DECLARATOR, FLOAT_LITERAL, INT_LITERAL, LITERAL};

use super::support::limit;

/// `10000000` and `100000000` are hard to tell apart; `10_000_000` is not.
///
/// Reported is a decimal literal without underscores whose digits before any decimal point
/// number at least the parameter `min-digits`, 7 by default. The value of `serialVersionUID`
/// is left alone.
pub(crate) struct LongNumberWithoutSeparators(RuleInfo);

impl LongNumberWithoutSeparators {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-number-without-separators",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a long decimal number is written without underscores between groups of digits",
            &[(
                "min-digits",
                ParamValue::Integer(7),
                "the fewest digits before the decimal point that call for underscores",
            )],
        ))
    }
}

impl Default for LongNumberWithoutSeparators {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongNumberWithoutSeparators {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let min = limit(cx, "min-digits").max(2);
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            if token.kind() != INT_LITERAL && token.kind() != FLOAT_LITERAL {
                continue;
            }
            let text = token.text();
            if text.len() < min
                || text.contains(&b'_')
                || text.starts_with(b"0x")
                || text.starts_with(b"0X")
                || text.starts_with(b"0b")
                || text.starts_with(b"0B")
            {
                continue;
            }
            let digits = text.iter().take_while(|b| b.is_ascii_digit()).count();
            if digits < min || (token.kind() == INT_LITERAL && text[0] == b'0') {
                continue;
            }
            let serial = literal.ancestors().find(|a| a.kind() == DECLARATOR).is_some_and(|d| {
                d.child(tx0_java::kind::NAME).is_some_and(|n| n.text() == b"serialVersionUID")
            });
            if !serial {
                found.push(literal);
            }
        }
        for literal in found {
            cx.report(literal, "this long number has no underscores between groups of digits").emit();
        }
    }
}
