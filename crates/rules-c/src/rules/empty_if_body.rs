use tx0_c::kind::{CALL_EXPR, EMPTY_STMT, IF_STMT, R_PAREN};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::is_directive;

/// `if (x == 1);` followed by a block: the `;` right after the condition is the whole body
/// of the `if`, so the block after it runs whatever the condition.
///
/// Only a `;` on the line of the condition, with no comment before it, counts, and only
/// for an `if` without `else`. A condition with a call is left alone: `if (write(...));` is
/// a way of ignoring a result that the compiler warns about.
pub(crate) struct EmptyIfBody(RuleInfo);

impl EmptyIfBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-if-body",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a semicolon right after the condition of an `if` is its whole body",
        ))
    }
}

impl Default for EmptyIfBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyIfBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let parts: Vec<_> = stmt.children().filter(|c| !is_directive(c.kind())).collect();
            let [condition, body] = parts.as_slice() else { continue };
            if body.kind() != EMPTY_STMT {
                continue;
            }
            let Some(semicolon) = body.first_token() else { continue };
            let Some(paren) = semicolon.prev_token().filter(|t| t.kind() == R_PAREN) else { continue };
            let Some(between) =
                cx.text().get(paren.text_range().end as usize..semicolon.text_range().start as usize)
            else {
                continue;
            };
            if between.contains('\n') || between.contains("/*") || between.contains("//") {
                continue;
            }
            let calls =
                condition.kind() == CALL_EXPR || condition.descendants().any(|n| n.kind() == CALL_EXPR);
            if calls || !as_written(&scopes, stmt) {
                continue;
            }
            cx.report(*body, "the `;` after the condition is the whole body of the `if`")
                .label(*condition, "the condition decides nothing")
                .note("the statement after the `;` runs whatever the condition; remove the `;` if it belongs to the `if`")
                .emit();
        }
    }
}
