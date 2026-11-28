use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{AS_EXPR, LITERAL, LITERAL_TYPE};

use super::info;
use crate::syntax::unparen;

/// `"left" as "left"` repeats the value to keep its literal type. `as const` does that for
/// any literal, array or object without writing the value twice.
///
/// Reported are `as` expressions whose operand is a literal and whose type is the same
/// literal.
pub(crate) struct LiteralAssertedAsItself(RuleInfo);

impl LiteralAssertedAsItself {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-asserted-as-itself",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a literal is asserted to its own literal type, as `\"a\" as \"a\"`, where `as const` says the same",
        ))
    }
}

impl Default for LiteralAssertedAsItself {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralAssertedAsItself {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(" as ") {
            return;
        }
        for expr in cx.nodes_of(AS_EXPR) {
            let (Some(value), Some(kind)) = (expr.first_child().map(unparen), expr.children().last()) else {
                continue;
            };
            if value.kind() == LITERAL
                && kind.kind() == LITERAL_TYPE
                && crate::syntax::same_tokens(value, kind)
            {
                cx.report(expr, "this literal is asserted to its own type; `as const` says the same").emit();
            }
        }
    }
}
