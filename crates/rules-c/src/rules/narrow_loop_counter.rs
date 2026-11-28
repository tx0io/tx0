use tx0_c::kind::{BINARY_EXPR, FOR_STMT, LT, LT_EQ, NEQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::operation;
use crate::types::int_width;

/// `for (unsigned char i = 0; i < n; i++)` with an `int n`: once `n` is above 255, the
/// counter wraps around to 0 before it reaches the bound, and the loop never ends.
///
/// The counter and the bound must be variables whose types the file shows.
pub(crate) struct NarrowLoopCounter(RuleInfo);

impl NarrowLoopCounter {
    pub(crate) fn new() -> Self {
        Self(info(
            "narrow-loop-counter",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop counter of type `char` or `short` is compared with a bound of a wider type, which it may never reach",
        ))
    }
}

impl Default for NarrowLoopCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NarrowLoopCounter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx.nodes_of(FOR_STMT).collect();
        for stmt in found {
            let Some(condition) = stmt.children().find(|c| c.kind() == BINARY_EXPR) else { continue };
            let Some(op) = operation(condition) else { continue };
            if ![LT, LT_EQ, NEQ].contains(&op.op()) {
                continue;
            }
            let (Some(counter), Some(bound)) = (scopes.decl_of(op.left), scopes.decl_of(op.right)) else {
                continue;
            };
            let (Some(narrow), Some(wide)) = (int_width(&counter), int_width(&bound)) else { continue };
            if narrow.bits >= 32 || wide.bits <= narrow.bits || !as_written(&scopes, condition) {
                continue;
            }
            if !crate::facts::changes(&scopes, stmt, counter) {
                continue;
            }
            let (c, b) = (crate::facts::name_of(counter.name), crate::facts::name_of(bound.name));
            cx.report(
                condition,
                format!("`{c}` has {} bits and may wrap before it reaches `{b}`", narrow.bits),
            )
            .emit();
        }
    }
}
