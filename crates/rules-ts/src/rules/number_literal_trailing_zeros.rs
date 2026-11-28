use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{LITERAL, NUMBER};

use super::info;

/// `1.0` and `1` are the same number in JavaScript, which has no separate integer type,
/// and `2.50` is `2.5`. The extra digits suggest a precision or type that is not there.
///
/// Reported are decimal number literals with a fractional part that ends in `0` or is
/// empty.
pub(crate) struct NumberLiteralTrailingZeros(RuleInfo);

impl NumberLiteralTrailingZeros {
    pub(crate) fn new() -> Self {
        Self(info(
            "number-literal-trailing-zeros",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a number literal has a trailing decimal point or zeros after it, as `1.0` or `2.50`",
        ))
    }
}

impl Default for NumberLiteralTrailingZeros {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NumberLiteralTrailingZeros {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(token) = literal.first_token().filter(|t| t.kind() == NUMBER) else { continue };
            let text = crate::syntax::token_str(token);
            if text.starts_with("0x")
                || text.starts_with("0X")
                || text.starts_with("0b")
                || text.starts_with("0o")
                || text.contains(['e', 'E'])
            {
                continue;
            }
            let Some((_, fraction)) = text.split_once('.') else { continue };
            if fraction.is_empty() || fraction.ends_with('0') {
                cx.report(literal, format!("`{text}` has digits after the point that change nothing")).emit();
            }
        }
    }
}
