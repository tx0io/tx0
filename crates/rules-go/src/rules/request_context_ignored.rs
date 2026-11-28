use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, FUNC_DECL, FUNC_LIT, PARAM_DECL, PARAM_LIST};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::called;

/// `rows, err := db.QueryContext(context.Background(), q)` in an HTTP handler: the
/// request's context ends when the client goes away or the server shuts down, but a fresh
/// context does not, so the query keeps running for nobody. `r.Context()` passes the end
/// of the request on.
///
/// Reported is a call of `context.Background` or `context.TODO` in a function, or a
/// function literal inside one, that has a parameter declared as `*http.Request` with a
/// name other than `_`, and no parameter of type `context.Context`, which
/// `fresh-context-with-parameter` covers.
pub(crate) struct RequestContextIgnored(RuleInfo);

impl RequestContextIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "request-context-ignored",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a handler starts work with a new context instead of the context of its request",
        ))
    }
}

impl Default for RequestContextIgnored {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a function has a named `*http.Request` parameter, and whether it has a
/// `context.Context` one.
fn params(scopes: &Scopes<'_>, function: SyntaxNode<'_>) -> (bool, bool) {
    let Some(list) = function.child(PARAM_LIST) else { return (false, false) };
    let mut request = false;
    let mut context = false;
    for decl in list.children().filter(|p| p.kind() == PARAM_DECL) {
        let named = decl.child_tokens().any(|t| t.kind() == tx0_go::kind::IDENT && t.text() != b"_");
        let Some(ty) = decl.children().last() else { continue };
        if scopes.imported(ty) == Some((b"context", b"Context")) {
            context = true;
        }
        let pointee = (ty.kind() == tx0_go::kind::POINTER_TYPE).then(|| ty.first_child()).flatten();
        if named && pointee.is_some_and(|t| scopes.imported(t) == Some((b"net/http", b"Request"))) {
            request = true;
        }
    }
    (request, context)
}

impl Rule for RequestContextIgnored {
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
            let Some((b"context", function @ (b"Background" | b"TODO"))) = called(&scopes, call) else {
                continue;
            };
            let mut request = false;
            let mut context = false;
            for f in call.ancestors().filter(|a| a.kind() == FUNC_DECL || a.kind() == FUNC_LIT) {
                let (r, c) = params(&scopes, f);
                request |= r;
                context |= c;
            }
            if request && !context {
                cx.report(call, format!("`context.{}()` ignores the context of the request", String::from_utf8_lossy(function)))
                    .note("pass `r.Context()`, or `context.WithoutCancel(r.Context())` for work that outlives the request")
                    .emit();
            }
        }
    }
}
