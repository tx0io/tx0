use tx0_c::kind::{MINUS, PREFIX_EXPR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::text;
use super::{as_written, info};
use crate::scope::Scopes;
use crate::types::int_width;

/// `offset = -length;` with `unsigned length`: negating an unsigned value gives a large
/// positive number, 2^N minus the value, not a negative one. Code that means a negative
/// offset needs a signed type first.
///
/// The operand must be a variable declared unsigned in the file, of at least 32 bits, since
/// narrower ones are promoted to `int` and negate as expected. Code that turns a magnitude
/// into a negative signed number writes `-v` on purpose and converts the result, so the
/// rule is strict.
pub(crate) struct UnsignedNegation(RuleInfo);

impl UnsignedNegation {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsigned-negation",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-191"],
            "an unsigned value is negated, which gives a large positive number",
        ))
    }
}

impl Default for UnsignedNegation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsignedNegation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[PREFIX_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.child_token(MINUS).is_none() {
                continue;
            }
            let Some(decl) = expr.first_child().and_then(|o| scopes.decl_of(o)) else { continue };
            if !int_width(&decl).is_some_and(|w| w.unsigned && w.bits >= 32) || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(
                expr,
                format!("`{}` is unsigned, so its negation is a large positive number", text(decl.name)),
            )
            .emit();
        }
    }
}
