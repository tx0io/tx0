use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BLOCK, BREAK_STMT, CLASS_DEF, CONTINUE_STMT, FINALLY_CLAUSE, FOR_STMT, FUNCTION_DEF, RETURN_STMT,
    WHILE_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// `return`, `break` or `continue` in a `finally` block: leaving the block this way
/// discards the exception that may be on its way out of the `try`, and replaces the value
/// a `return` in the `try` was returning. PEP 765 made these statements warnings in
/// Python 3.14. Statements in functions or classes defined inside the block, and `break`
/// and `continue` of loops inside it, do not leave it and are not reported.
pub(crate) struct FinallyControlFlow(RuleInfo);

impl FinallyControlFlow {
    pub(crate) fn new() -> Self {
        Self(info(
            "finally-control-flow",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `finally` block jumps away with `return`, `break` or `continue` and drops any pending exception",
        ))
    }
}

impl Default for FinallyControlFlow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinallyControlFlow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FINALLY_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for finally in cx.nodes_of(FINALLY_CLAUSE) {
            for stmt in finally.descendants() {
                let kind = stmt.kind();
                let statement = match kind {
                    k if k == RETURN_STMT => "return",
                    k if k == BREAK_STMT => "break",
                    k if k == CONTINUE_STMT => "continue",
                    _ => continue,
                };
                if !leaves(stmt, finally) {
                    continue;
                }
                cx.report(
                    stmt,
                    format!("`{statement}` in a `finally` block discards any exception in flight"),
                )
                .emit();
            }
        }
    }
}

/// Whether a statement inside a `finally` clause leaves the clause: it is not in a
/// function or class defined inside it, and a `break` or `continue` is not in the body of
/// a loop inside it. A statement in a `finally` clause nested in this one is left to the
/// inner clause.
fn leaves(stmt: SyntaxNode<'_>, finally: SyntaxNode<'_>) -> bool {
    let loop_control = stmt.kind() != RETURN_STMT;
    for ancestor in stmt.ancestors().take_while(|a| *a != finally) {
        let kind = ancestor.kind();
        if kind == FUNCTION_DEF || kind == CLASS_DEF || kind == FINALLY_CLAUSE {
            return false;
        }
        let loop_body = kind == BLOCK
            && ancestor.parent().is_some_and(|p| p.kind() == FOR_STMT || p.kind() == WHILE_STMT);
        if loop_control && loop_body {
            return false;
        }
    }
    true
}
