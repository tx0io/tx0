use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::reference_comparison::comparisons;
use crate::scope::Scopes;
use crate::syntax::one_line;
use crate::types::Type;

/// `count == limit` with two `Integer` variables compares references: it is true for small
/// values, which `Integer.valueOf` caches, and false for larger ones with the same value.
/// `equals`, or comparing the unboxed values, compares the numbers.
///
/// Both operands must be known to be of the same box among `Integer`, `Long`, `Short`,
/// `Byte`, `Character`, `Float` and `Double`; `Boolean` has only two values that are
/// usually shared. A comparison that is only a shortcut before `equals` on the same
/// operands is left alone, and so are comparisons in assertions. Code sometimes compares
/// boxes by reference on purpose, as with a sentinel object, so the rule is not in the
/// default tier.
pub(crate) struct BoxedIdentity(RuleInfo);

impl BoxedIdentity {
    pub(crate) fn new() -> Self {
        Self(info(
            "boxed-identity",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "boxed numbers are compared with `==` or `!=`, which compare references",
        ))
    }
}

impl Default for BoxedIdentity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoxedIdentity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let scopes = Scopes::of(cx);
        let boxed = |t: Type| t.is_boxed() && t != Type::Class("java.lang.Boolean");
        for (expr, operator, left, right) in comparisons(&scopes, tree.root(), boxed) {
            if crate::types::type_of(&scopes, left) != crate::types::type_of(&scopes, right) {
                continue;
            }
            let (left, right) = (one_line(cx, left), one_line(cx, right));
            cx.report(
                expr,
                format!("`{left} {operator} {right}` compares the references of two boxed numbers"),
            )
            .note("equal numbers can be different objects; `equals` compares the values")
            .emit();
        }
    }
}
