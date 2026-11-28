use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BLOCK, BREAK_STMT, CONTINUE_STMT, EMPTY_STMT, GOTO_STMT, LABELED_STMT, LOCAL_FUNCTION, RETURN_STMT,
    SWITCH_SECTION, THROW_STMT, YIELD_STMT,
};
use tx0_rule::{Context, Rule};

use crate::syntax::statements;

use super::info;

/// A statement right after a jump in the same block cannot be reached, unless it has a label
/// that a `goto` targets. Local functions are declarations and may follow a `return`; they
/// are left alone, as are stray semicolons and a `yield break` after a `throw`, which some
/// iterators use to make the method an iterator.
pub(crate) struct UnreachableStatement(RuleInfo);

impl UnreachableStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "unreachable-statement",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a statement follows a `return`, `throw`, `break`, `continue` or `goto` in the same block and never runs",
        ))
    }
}

impl Default for UnreachableStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreachableStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [BLOCK, SWITCH_SECTION] {
            for block in cx.nodes_of(kind) {
                let mut after_jump = false;
                for stmt in statements(block) {
                    let k = stmt.kind();
                    if k == LOCAL_FUNCTION
                        || k == EMPTY_STMT
                        || (k == YIELD_STMT && stmt.text().ends_with(b"break;"))
                    {
                        continue;
                    }
                    if k == LABELED_STMT {
                        after_jump = false;
                        continue;
                    }
                    if after_jump {
                        cx.report(stmt, "this statement can never run").emit();
                        break;
                    }
                    after_jump = [RETURN_STMT, THROW_STMT, BREAK_STMT, CONTINUE_STMT, GOTO_STMT].contains(&k);
                }
            }
        }
    }
}
