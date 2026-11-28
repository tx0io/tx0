use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BLOCK, ELSE_KW, IF_STMT};

use super::{info, shape};
use crate::syntax::completes;

/// `if (x) { return a; } else { b(); }` nests the rest of the function in an `else` that
/// can only run when the `if` branch did not leave: the code after the `if` would run in
/// exactly the same cases without the extra level.
///
/// Reported are `else` branches, not `else if`, of `if` statements whose branch always ends
/// with `return`, `throw`, `break` or `continue`, when the `if` is not itself the `else` of
/// another, where removing the `else` would change the chain.
pub(crate) struct ElseAfterReturn(RuleInfo);

impl ElseAfterReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-after-return",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `else` follows a branch that always leaves, so it only adds nesting",
        ))
    }
}

impl Default for ElseAfterReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseAfterReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(IF_STMT) {
            let Some(else_kw) = statement.child_token(ELSE_KW) else { continue };
            let parts: Vec<_> = statement.children().collect();
            let [_, then, otherwise] = parts.as_slice() else { continue };
            if otherwise.kind() == IF_STMT || statement.parent().is_some_and(|p| p.kind() == IF_STMT) {
                continue;
            }
            if then.kind() != BLOCK || completes(*then) {
                continue;
            }
            cx.report_span(
                shape::span_of(else_kw),
                crate::symbol(statement),
                "the `if` branch always leaves, so this `else` only adds nesting",
            )
            .emit();
        }
    }
}
