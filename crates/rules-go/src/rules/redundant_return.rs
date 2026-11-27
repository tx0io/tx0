use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{BLOCK, EXPR_LIST, FUNC_DECL, FUNC_LIT, RESULT, RETURN_STMT};
use tx0_rule::{Context, Rule, replace};

use super::info;
use crate::syntax::statements;

/// `func reset() { ...; return }`: a function without results returns when it reaches its
/// closing brace, so a `return` as its last statement adds nothing.
///
/// The `return` must have no values, be the last statement of the body of a function or
/// function literal without results. The fix deletes it and
/// is safe.
pub(crate) struct RedundantReturn(RuleInfo);

impl RedundantReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-return",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a function without results ends with a bare `return`, which it would do anyway",
        ))
    }
}

impl Default for RedundantReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [FUNC_DECL, FUNC_LIT] {
            for function in cx.nodes_of(kind) {
                if function.child(RESULT).is_some() {
                    continue;
                }
                let Some(body) = function.child(BLOCK) else { continue };
                let stmts = statements(body);
                let Some(last) = stmts.last().filter(|s| s.kind() == RETURN_STMT) else { continue };
                if stmts.len() < 2 || last.child(EXPR_LIST).is_some() {
                    continue;
                }
                cx.report(*last, "this `return` at the end of a function without results does nothing")
                    .fix(Applicability::Safe, "remove the `return`", vec![replace(*last, "")])
                    .emit();
            }
        }
    }
}
