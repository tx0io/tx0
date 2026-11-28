use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BLOCK, BREAK_STMT, CONTINUE_STMT, FINALLY_CLAUSE, LABELED_STMT, RETURN_STMT, SWITCH_STMT,
};

use super::info;
use crate::syntax::{LOOPS, in_nested_function, recovered};

/// `return`, `break` or `continue` that leaves a `finally` block replaces whatever the
/// `try` was doing: an exception it threw is silently lost, and a value it returned is
/// replaced.
///
/// Statements whose target is inside the `finally` block are fine: a `break` out of a loop
/// in it, or anything in a function defined in it. A `throw` replaces an exception too,
/// but still reports an error, as an assertion in a `finally` block does on purpose, and
/// is left alone.
pub(crate) struct UnsafeFinally(RuleInfo);

impl UnsafeFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsafe-finally",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`return`, `break` or `continue` leaves a `finally` block",
        ))
    }
}

impl Default for UnsafeFinally {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsafeFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FINALLY_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(FINALLY_CLAUSE).filter_map(|f| f.child(BLOCK)) {
            for stmt in block.descendants() {
                let keyword = match stmt.kind() {
                    k if k == RETURN_STMT => "return",
                    k if k == BREAK_STMT => "break",
                    k if k == CONTINUE_STMT => "continue",
                    _ => continue,
                };
                if in_nested_function(stmt, block) || !leaves(stmt, block) || recovered(stmt) {
                    continue;
                }
                cx.report(
                    stmt,
                    format!("`{keyword}` in a `finally` block discards what the `try` returned or threw"),
                )
                .emit();
            }
        }
    }
}

/// Whether a jump inside `block` goes somewhere outside it.
fn leaves(stmt: SyntaxNode<'_>, block: SyntaxNode<'_>) -> bool {
    let mut inside = stmt.ancestors().take_while(|a| *a != block);
    let kind = stmt.kind();
    if kind == RETURN_STMT {
        return true;
    }
    match stmt.first_child() {
        Some(label) => !inside
            .any(|a| a.kind() == LABELED_STMT && a.first_child().is_some_and(|l| l.text() == label.text())),
        None if kind == BREAK_STMT => !inside.any(|a| LOOPS.contains(&a.kind()) || a.kind() == SWITCH_STMT),
        None => !inside.any(|a| LOOPS.contains(&a.kind())),
    }
}
