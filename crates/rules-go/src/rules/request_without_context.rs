use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_DECL, FUNC_LIT, PARAM_DECL, PARAM_LIST};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `req, err := http.NewRequest("GET", url, nil)` in `func fetch(ctx context.Context, ...)`:
/// the request does not carry the caller's context, so cancelling it or reaching its
/// deadline does not stop the request, which keeps going until the server answers.
/// `http.NewRequestWithContext(ctx, ...)` ties the two together.
///
/// Reported is a call of `http.NewRequest`, `http.Get`, `http.Head`, `http.Post` or
/// `http.PostForm` in a function, or a function literal inside one, that has a parameter
/// of type `context.Context` with a name other than `_`, unless the function attaches a
/// context later with a method `WithContext`.
pub(crate) struct RequestWithoutContext(RuleInfo);

impl RequestWithoutContext {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-without-context",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an outgoing request is made without the context the function was given",
        ))
    }
}

impl Default for RequestWithoutContext {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a function declares a named parameter of type `context.Context`.
fn has_context(scopes: &Scopes<'_>, function: SyntaxNode<'_>) -> bool {
    let Some(params) = function.child(PARAM_LIST) else { return false };
    params.children().filter(|p| p.kind() == PARAM_DECL).any(|decl| {
        let named = decl.child_tokens().any(|t| t.kind() == tx0_go::kind::IDENT && t.text() != b"_");
        let ty = decl.children().last();
        named && ty.is_some_and(|t| scopes.imported(t) == Some((b"context", b"Context")))
    })
}

impl Rule for RequestWithoutContext {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"net/http") || !scope::imports(tree, b"context") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"net/http", function @ (b"NewRequest" | b"Get" | b"Head" | b"Post" | b"PostForm"))) =
                called(&scopes, call)
            else {
                continue;
            };
            let functions: Vec<_> =
                call.ancestors().filter(|a| a.kind() == FUNC_DECL || a.kind() == FUNC_LIT).collect();
            // A request that gets the context later, with `req.WithContext(ctx)`, carries it.
            let attached = functions.last().is_some_and(|f| {
                f.descendants().any(|c| matches!(crate::syntax::method_call(c), Some((_, b"WithContext"))))
            });
            if attached || !functions.iter().any(|f| has_context(&scopes, *f)) {
                continue;
            }
            let instead = if function == b"NewRequest" {
                "use `http.NewRequestWithContext` with the context"
            } else {
                "build the request with `http.NewRequestWithContext` and send it with a client"
            };
            cx.report(
                call,
                format!("`http.{}` ignores the context of the function", String::from_utf8_lossy(function)),
            )
            .note(instead)
            .emit();
        }
    }
}
