use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{LOOP_STMT, STMT_LIST, WHILE_STMT};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::flow::has_exit;
use crate::syntax::{binary, integer, literal_token, unparen};

/// A `LOOP` without an `EXIT`, `RETURN`, `GOTO` or raised error in its body never ends, nor
/// does `WHILE 1 = 1` without `BREAK`. Errors raised by statements in the body may end it,
/// but a loop that relies on that had better say so.
pub(crate) struct LoopWithoutExit(RuleInfo);

impl LoopWithoutExit {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-without-exit",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a loop has no way out: no exit, return, jump or raised error, and its condition is always true",
        ))
    }
}

impl Default for LoopWithoutExit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopWithoutExit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let loops: Vec<SyntaxNode<'_>> = cx.nodes_of(LOOP_STMT).chain(cx.nodes_of(WHILE_STMT)).collect();
        for node in loops {
            if node.kind() == WHILE_STMT && !node.first_child().is_some_and(always_true) {
                continue;
            }
            let Some(body) = node.child(STMT_LIST) else { continue };
            // A loop inside a block with exception handlers may end by an error on purpose,
            // as reading a LOB until `NO_DATA_FOUND` does.
            let handled =
                node.ancestors().take_while(|a| !crate::syntax::ROUTINES.contains(&a.kind())).any(|a| {
                    a.kind() == tx0_sql::kind::BLOCK && a.child(tx0_sql::kind::EXCEPTION_SECTION).is_some()
                });
            // A pipelined function's loop ends when its reader stops reading.
            let pipes = body
                .descendants()
                .any(|d| d.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case(b"pipe")));
            if has_exit(body) || handled || pipes || crate::syntax::has_error(node) {
                continue;
            }
            super::report(cx, node, "this loop never ends: nothing in it leaves the loop").emit();
        }
    }
}

/// Whether a condition is written to be always true: `1 = 1`, `TRUE`, `1`.
fn always_true(condition: SyntaxNode<'_>) -> bool {
    let condition = unparen(condition);
    if let Some(b) = binary(condition) {
        return b.op.kind() == tx0_sql::kind::EQ
            && integer(b.left).is_some()
            && integer(b.left) == integer(b.right);
    }
    literal_token(condition).is_some_and(|t| t.kind() == tx0_sql::kind::TRUE_KW)
        || integer(condition) == Some(1)
}
