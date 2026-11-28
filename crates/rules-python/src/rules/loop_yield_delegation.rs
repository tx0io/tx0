use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Span};
use tx0_python::kind::{
    ASYNC_KW, BLOCK, ELSE_CLAUSE, EXPR_STMT, FOR_KW, FOR_STMT, FROM_KW, FUNCTION_DEF, NAME, YIELD_EXPR,
};
use tx0_rule::{Context, Rule, Triggers, replace};

use super::info;

/// `for item in items: yield item` hands on the items one by one; `yield from items` does the
/// same and also passes on values sent into the generator and its `close` and `throw`.
/// Async generators, which cannot use `yield from`, and loops with an `else` block are not
/// affected. The fix writes `yield from` and is unsafe because of the forwarded calls.
pub(crate) struct LoopYieldDelegation(RuleInfo);

impl LoopYieldDelegation {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-yield-delegation",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a `for` loop only yields each item of an iterable, which `yield from` does directly",
        ))
    }
}

impl Default for LoopYieldDelegation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopYieldDelegation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_STMT) {
            if stmt.child_token(ASYNC_KW).is_some() || stmt.child(ELSE_CLAUSE).is_some() {
                continue;
            }
            let mut parts = stmt.children();
            let (Some(target), Some(iterable), Some(block)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let body: Vec<_> = block.children().collect();
            let [only] = body.as_slice() else { continue };
            if block.kind() != BLOCK || only.kind() != EXPR_STMT || target.kind() != NAME {
                continue;
            }
            let Some(yield_expr) =
                only.first_child().filter(|y| y.kind() == YIELD_EXPR && y.child_token(FROM_KW).is_none())
            else {
                continue;
            };
            if !yield_expr.first_child().is_some_and(|v| v.kind() == NAME && v.text() == target.text()) {
                continue;
            }
            let in_async = stmt
                .ancestors()
                .find(|a| a.kind() == FUNCTION_DEF)
                .is_some_and(|f| f.child_token(ASYNC_KW).is_some());
            if in_async {
                continue;
            }
            let fixed = format!("yield from {}", cx.text_of(iterable));
            let Some(keyword) = stmt.child_token(FOR_KW) else { continue };
            let range = keyword.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(stmt),
                "this loop only yields each item; `yield from` does that directly",
            )
            .fix(Applicability::Unsafe, "write `yield from`", vec![replace(stmt, fixed)])
            .emit();
        }
    }
}
