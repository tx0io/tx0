use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BLOCK, BREAK_STMT, CLASS_DEF, ELSE_CLAUSE, FOR_STMT, FUNCTION_DEF, LAMBDA_EXPR, WHILE_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// `for ... else` or `while ... else` without a `break` in the loop: the `else` block runs
/// whenever the loop ends without `break`, so without one it runs whenever the loop ends,
/// and its code might as well follow the loop. The `else` was likely meant to run when
/// nothing was found, which needs a `break` when something is.
pub(crate) struct LoopElseWithoutBreak(RuleInfo);

impl LoopElseWithoutBreak {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-else-without-break",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop has an `else` block but no `break`, so the block runs like code after the loop",
        ))
    }
}

impl Default for LoopElseWithoutBreak {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a loop body has a `break` of its own loop.
pub(crate) fn breaks(body: SyntaxNode<'_>) -> bool {
    let mut stack: Vec<SyntaxNode<'_>> = body.children().collect();
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if kind == BREAK_STMT {
            return true;
        }
        if kind == FOR_STMT || kind == WHILE_STMT {
            stack.extend(node.children().filter(|c| c.kind() == ELSE_CLAUSE));
        } else if ![FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&kind) {
            stack.extend(node.children());
        }
    }
    false
}

impl Rule for LoopElseWithoutBreak {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [FOR_STMT, WHILE_STMT] {
            for stmt in cx.nodes_of(kind) {
                let (Some(body), Some(otherwise)) = (stmt.child(BLOCK), stmt.child(ELSE_CLAUSE)) else {
                    continue;
                };
                if breaks(body) {
                    continue;
                }
                let Some(keyword) = otherwise.first_token() else { continue };
                let range = keyword.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(stmt),
                    "the loop has no `break`, so this `else` block runs whenever the loop ends, like code after it",
                )
                .emit();
            }
        }
    }
}
