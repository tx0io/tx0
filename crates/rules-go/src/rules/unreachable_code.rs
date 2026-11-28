use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{
    BLOCK, BREAK_STMT, CALL_EXPR, CASE_CLAUSE, COLON, COMM_CLAUSE, CONTINUE_STMT, EXPR_STMT,
    FALLTHROUGH_STMT, GOTO_STMT, LABELED_STMT, NAME, RETURN_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// Statements after `return`, `goto`, `break`, `continue`, `fallthrough` or `panic(...)`
/// in the same block never run. A labelled statement is reachable through its label and
/// ends the unreachable part.
pub(crate) struct UnreachableCode(RuleInfo);

impl UnreachableCode {
    pub(crate) fn new() -> Self {
        Self(info("unreachable-code", Tier::Default, Level::Warning, &["bug"], "code that can never run"))
    }
}

impl Default for UnreachableCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnreachableCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BLOCK, CASE_CLAUSE, COMM_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for list in crate::syntax::nodes_of_kinds(cx, &[BLOCK, CASE_CLAUSE, COMM_CLAUSE]) {
            let statements = statements(list);
            for pair in statements.windows(2) {
                let (last, next) = (pair[0], pair[1]);
                if terminates(last) && next.kind() != LABELED_STMT {
                    cx.report(next, "this code is never reached").label(last, "control leaves here").emit();
                    break;
                }
            }
        }
    }
}

/// The statements of a block, or of a case clause after its colon.
fn statements(list: SyntaxNode<'_>) -> Vec<SyntaxNode<'_>> {
    let start = if list.kind() == BLOCK {
        0
    } else {
        match list.child_token(COLON) {
            Some(colon) => colon.text_range().end,
            None => return Vec::new(),
        }
    };
    list.children().filter(|n| n.text_range().start >= start).collect()
}

fn terminates(stmt: SyntaxNode<'_>) -> bool {
    let kind = stmt.kind();
    if [RETURN_STMT, GOTO_STMT, BREAK_STMT, CONTINUE_STMT, FALLTHROUGH_STMT].contains(&kind) {
        return true;
    }
    // A call of the built-in `panic`.
    kind == EXPR_STMT
        && stmt.first_child().is_some_and(|call| {
            call.kind() == CALL_EXPR
                && call.first_child().is_some_and(|f| f.kind() == NAME && f.text() == b"panic")
        })
}
