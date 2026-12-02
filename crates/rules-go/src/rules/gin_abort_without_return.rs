use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{EXPR_STMT, IF_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::request::{Framework, Web};
use crate::scope::Scopes;
use crate::syntax::{If, method_call, statement_call, statements};

/// ```go
/// if err != nil {
///     c.AbortWithStatusJSON(http.StatusBadRequest, gin.H{"error": err.Error()})
/// }
/// c.JSON(http.StatusOK, result)
/// ```
/// `AbortWithStatus` and its siblings write the error response and keep the handlers
/// after this one from running, but they do not stop this one: it goes on, does the work
/// the error should have stopped and writes a second response after the first. A
/// `return` after the abort was meant.
///
/// The call must be `AbortWithStatus`, `AbortWithStatusJSON`, `AbortWithStatusPureJSON`
/// or `AbortWithError` on a parameter declared as `*gin.Context`, as the last statement
/// of the branch of an `if` without `else`, and the `if` must be followed by another
/// statement in its block other than a `return` or a call of `Next`.
pub(crate) struct GinAbortWithoutReturn(RuleInfo);

impl GinAbortWithoutReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "gin-abort-without-return",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a gin handler aborts with an error response and then carries on",
        ))
    }
}

impl Default for GinAbortWithoutReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GinAbortWithoutReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT]).imports(&["github.com/gin-gonic/gin"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let web = Web::of(cx.tree());
        if !web.any() {
            return;
        }
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(parts) = If::of(stmt) else { continue };
            if parts.otherwise.is_some() {
                continue;
            }
            let Some(last) = statements(parts.then).last().copied() else { continue };
            if last.kind() != EXPR_STMT {
                continue;
            }
            let Some(call) = statement_call(last) else { continue };
            let Some((receiver, method)) = method_call(call) else { continue };
            if !matches!(
                method,
                b"AbortWithStatus" | b"AbortWithStatusJSON" | b"AbortWithStatusPureJSON" | b"AbortWithError"
            ) || web.context(&scopes, receiver) != Some(Framework::Gin)
            {
                continue;
            }
            let Some(parent) = stmt.parent() else { continue };
            let siblings = statements(parent);
            let Some(at) = siblings.iter().position(|s| *s == stmt) else { continue };
            let Some(next) = siblings.get(at + 1).filter(|n| n.kind() != RETURN_STMT) else { continue };
            let next_is_next = statement_call(*next).and_then(method_call).is_some_and(|(_, m)| m == b"Next");
            if next.kind() == EXPR_STMT && next_is_next {
                continue;
            }
            let method = String::from_utf8_lossy(method).into_owned();
            cx.report(call, format!("the handler goes on after `{method}`"))
                .label(*next, "this still runs")
                .note("return after aborting; the abort only stops the handlers after this one")
                .emit();
        }
    }
}
