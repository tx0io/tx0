use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{FLOAT_LITERAL, INT_LITERAL, LITERAL};

/// `10l` is easily read as `101`. Upper case suffixes, `10L`, `1.5F`, `2D`, cannot be
/// mistaken for digits.
///
/// Reported is an integer literal ending in `l` and a floating-point literal ending in `f`
/// or `d`, outside hexadecimal literals. The fix writes the suffix in upper case.
pub(crate) struct LowercaseLiteralSuffix(RuleInfo);

impl LowercaseLiteralSuffix {
    pub(crate) fn new() -> Self {
        Self(info(
            "lowercase-literal-suffix",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a numeric literal ends in a lower case l, f or d, and l looks like the digit 1",
        ))
    }
}

impl Default for LowercaseLiteralSuffix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LowercaseLiteralSuffix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[LITERAL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token() else { continue };
            let text = token.text();
            let Some(&last) = text.last() else { continue };
            let hex = text.len() > 1 && (text[1] == b'x' || text[1] == b'X');
            let lower = (token.kind() == INT_LITERAL && last == b'l')
                || (token.kind() == FLOAT_LITERAL && !hex && (last == b'f' || last == b'd'));
            if lower {
                found.push((literal, token.text_range().end, last));
            }
        }
        for (literal, end, last) in found {
            let edit = Edit {
                span: Span::new(end - 1, end),
                replacement: (last as char).to_ascii_uppercase().to_string(),
            };
            cx.report(literal, "the suffix of this literal is in lower case")
                .fix(Applicability::Safe, "write the suffix in upper case", vec![edit])
                .emit();
        }
    }
}
