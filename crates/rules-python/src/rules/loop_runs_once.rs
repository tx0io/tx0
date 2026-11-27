use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BLOCK, BREAK_STMT, CLASS_DEF, CONTINUE_STMT, ELSE_CLAUSE, FOR_STMT, FUNCTION_DEF, LAMBDA_EXPR,
    RAISE_STMT, RETURN_STMT, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// A `while` loop whose body always ends with `break`, `return` or `raise` never gets to a
/// second pass: the loop is an `if` in disguise, or a statement that was meant to be
/// inside a condition is not.
///
/// Loops that `continue` somewhere are left alone, since `continue` starts another pass.
/// `for` loops are not reported: leaving one in its first pass is the common way to take
/// the first item of an iterable or to test that it has one.
pub(crate) struct LoopRunsOnce(RuleInfo);

impl LoopRunsOnce {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-runs-once",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop's body always leaves the loop, so it runs at most once",
        ))
    }
}

impl Default for LoopRunsOnce {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopRunsOnce {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        {
            for stmt in cx.nodes_of(WHILE_STMT) {
                let Some(body) = stmt.child(BLOCK) else { continue };
                let Some(last) = body.children().last() else { continue };
                let ends = [BREAK_STMT, RETURN_STMT, RAISE_STMT].contains(&last.kind());
                if !ends || continues(body) {
                    continue;
                }
                cx.report(last, "this ends every pass of the `while` loop, so it runs at most once")
                    .label(stmt, "the loop")
                    .emit();
            }
        }
    }
}

/// Whether a loop body has a `continue` of its own loop.
fn continues(body: SyntaxNode<'_>) -> bool {
    let mut stack: Vec<SyntaxNode<'_>> = body.children().collect();
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if kind == CONTINUE_STMT {
            return true;
        }
        if ![FOR_STMT, WHILE_STMT, FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&kind) {
            stack.extend(node.children());
        } else if kind == FOR_STMT || kind == WHILE_STMT {
            // A `continue` in the `else` of a nested loop belongs to this one.
            stack.extend(node.children().filter(|c| c.kind() == ELSE_CLAUSE));
        }
    }
    false
}
