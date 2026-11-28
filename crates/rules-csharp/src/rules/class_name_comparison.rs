use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, IDENT, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, is_string_literal, operation, unparen};

/// `value.GetType().Name == "Order"` matches any type named `Order`, in any namespace, misses
/// subclasses, and silently breaks when the class is renamed. `value is Order` says what is
/// meant.
pub(crate) struct ClassNameComparison(RuleInfo);

impl ClassNameComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-name-comparison",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a type is tested by comparing the name of `GetType()` with a string",
        ))
    }
}

impl Default for ClassNameComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassNameComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            for (side, other) in [(op.left, op.right), (op.right, op.left)] {
                let side = unparen(side);
                if side.kind() != MEMBER_ACCESS || !is_string_literal(other) {
                    continue;
                }
                let last = side.child_tokens().filter(|t| t.kind() == IDENT).last();
                let Some(receiver) = side.first_child().and_then(Call::of) else { continue };
                if last.is_some_and(|t| t.text() == b"Name" || t.text() == b"FullName")
                    && receiver.named("GetType")
                    && receiver.arg_count() == 0
                {
                    cx.report(expr, "a type is tested by its name").note("use `is` with the type").emit();
                }
            }
        }
    }
}
