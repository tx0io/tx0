use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{AWAIT_EXPR, AWAIT_KW, BLOCK, CATCH_CLAUSE, FINALLY_CLAUSE, RETURN_STMT, TRY_STMT};

use super::info;
use crate::syntax::{enclosing_function, is_async_function, recovered, token_span, unparen};

/// `return await load();` outside any `try`: an async function returns a promise that
/// follows the returned one in any case, so `await` there only adds a step. Inside a `try`
/// block, or a `catch` with a `finally`, it is needed and left alone; `return-skips-catch`
/// reports where it is missing.
///
/// The fix removes `await`. Stack traces of a rejection then no longer show this function,
/// so it is offered as unsafe.
pub(crate) struct RedundantReturnAwait(RuleInfo);

impl RedundantReturnAwait {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-return-await",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`return await` outside a `try` waits for a promise the async function would return anyway",
        ))
    }
}

impl Default for RedundantReturnAwait {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantReturnAwait {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for ret in cx.nodes_of(RETURN_STMT) {
            let Some(value) = ret.first_child().map(unparen).filter(|v| v.kind() == AWAIT_EXPR) else {
                continue;
            };
            let Some(keyword) = value.child_token(AWAIT_KW) else { continue };
            let Some(function) = enclosing_function(ret).filter(|f| is_async_function(*f)) else { continue };
            if protected(ret, function) || recovered(ret) {
                continue;
            }
            let mut end = keyword.text_range().end;
            if let Some(next) = keyword.next_token() {
                end = next.text_range().start;
            }
            let span = token_span(keyword);
            let edit = Edit { span: tx0_diagnostics::Span::new(span.start, end), replacement: String::new() };
            cx.report_span(
                span,
                crate::symbol(ret),
                "this `await` is not needed; the promise is returned in any case",
            )
            .fix(Applicability::Unsafe, "remove `await`", vec![edit])
            .emit();
        }
    }
}

/// Whether a statement is in a `try` block, or in a `catch` block of a statement with a
/// `finally`, inside the same function.
fn protected(stmt: SyntaxNode<'_>, function: SyntaxNode<'_>) -> bool {
    let mut child = stmt;
    for ancestor in stmt.ancestors().take_while(|a| *a != function) {
        if ancestor.kind() == TRY_STMT && ancestor.child(BLOCK) == Some(child) {
            return true;
        }
        if ancestor.kind() == CATCH_CLAUSE
            && ancestor.parent().is_some_and(|t| t.child(FINALLY_CLAUSE).is_some())
        {
            return true;
        }
        child = ancestor;
    }
    false
}
