use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, EXPR_LIST, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_syntax::SyntaxNode;

use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, method_call, unparen};

/// `http.Get(url)`: the functions of `net/http` that send a request use
/// `http.DefaultClient`, which has no timeout, so a server that accepts the connection
/// and never answers keeps the call, and the goroutine making it, waiting forever. A
/// client with a `Timeout`, or a request made with a context that has a deadline, bounds
/// the wait.
///
/// Reported are calls of `http.Get`, `http.Head`, `http.Post` and `http.PostForm`, and
/// calls of a method of `http.DefaultClient`, resolved through the imports. `Do` with a
/// request made by `http.NewRequestWithContext` in the function is left alone unless the
/// context is `context.Background()` or `context.TODO()`: a context from the caller or
/// from `context.WithTimeout` may bound the wait.
pub(crate) struct DefaultHttpClient(RuleInfo);

impl DefaultHttpClient {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "default-http-client",
            Tier::Recommended,
            Level::Warning,
            &["bug", "reliability"],
            "a request is sent with the default HTTP client, which never times out",
        );
        info.version = 2;
        Self(info)
    }
}

impl Default for DefaultHttpClient {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultHttpClient {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let shown = match called(&scopes, call) {
                Some((b"net/http", f @ (b"Get" | b"Head" | b"Post" | b"PostForm"))) => {
                    format!("`http.{}`", String::from_utf8_lossy(f))
                }
                _ => match method_call(call) {
                    Some((client, method @ (b"Do" | b"Get" | b"Head" | b"Post" | b"PostForm")))
                        if unparen(client).kind() == SELECTOR_EXPR
                            && scopes.imported(unparen(client)) == Some((b"net/http", b"DefaultClient")) =>
                    {
                        if method == b"Do"
                            && arguments(call).first().is_some_and(|r| with_context(&scopes, *r))
                        {
                            continue;
                        }
                        "`http.DefaultClient`".to_owned()
                    }
                    _ => continue,
                },
            };
            cx.report(call, format!("{shown} sends the request without a timeout"))
                .note(
                    "use an `http.Client` with a `Timeout`, or a request with a context that has a deadline",
                )
                .emit();
        }
    }
}

/// Whether a request is a local variable made by `http.NewRequestWithContext` with a context
/// other than `context.Background()` or `context.TODO()`, which the caller or the function
/// may give a deadline.
fn with_context(scopes: &Scopes<'_>, request: SyntaxNode<'_>) -> bool {
    let request = unparen(request);
    if request.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Var, node, package_level: false, .. }) = scopes.resolve(request)
    else {
        return false;
    };
    let Some(values) = node.children().filter(|n| n.kind() == EXPR_LIST).last() else { return false };
    let mut values = values.children().map(unparen);
    let (Some(made), None) = (values.next(), values.next()) else { return false };
    if made.kind() != CALL_EXPR || called(scopes, made) != Some((b"net/http", b"NewRequestWithContext")) {
        return false;
    }
    arguments(made).first().is_some_and(|ctx| {
        !matches!(called(scopes, unparen(*ctx)), Some((b"context", b"Background" | b"TODO")))
    })
}
