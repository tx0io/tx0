use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{EXPR_STMT, IF_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{If, called, statement_call, statements};

/// ```go
/// if err != nil {
///     http.Error(w, err.Error(), http.StatusBadRequest)
/// }
/// json.NewEncoder(w).Encode(result)
/// ```
/// `http.Error` writes the response, but the handler goes on: it writes more to the same
/// response, which the client receives glued to the error, and does the work that the
/// error should have stopped. A `return` after `http.Error` was meant.
///
/// The call must be `http.Error` of `net/http`, resolved through the imports, as the last
/// statement of the branch of an `if` without `else`, and the `if` must be followed by
/// another statement in its block other than a `return`.
pub(crate) struct HttpErrorWithoutReturn(RuleInfo);

impl HttpErrorWithoutReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "http-error-without-return",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a handler writes an error response and then carries on as if the request had succeeded",
        ))
    }
}

impl Default for HttpErrorWithoutReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HttpErrorWithoutReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT]).imports(&["net/http"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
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
            if called(&scopes, call) != Some((b"net/http", b"Error")) {
                continue;
            }
            let Some(parent) = stmt.parent() else { continue };
            let siblings = statements(parent);
            let Some(at) = siblings.iter().position(|s| *s == stmt) else { continue };
            let Some(next) = siblings.get(at + 1).filter(|n| n.kind() != RETURN_STMT) else { continue };
            cx.report(call, "the handler goes on after `http.Error`")
                .label(*next, "this still runs")
                .note("return after writing the error response")
                .emit();
        }
    }
}
