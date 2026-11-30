use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{COMPOSITE_LIT, NAME, POINTER_TYPE, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::resource::{Names, acquisitions, uses};
use crate::scope::{self, Decl, Scopes, Target};
use crate::syntax::{called, method_call, unparen};

/// `resp, err := http.Get(url)` in a function that never calls `resp.Body.Close()`: the
/// client keeps the connection of an open body, so it can neither reuse it for the next
/// request nor free it, and a program that does this in a loop runs out of connections or
/// file descriptors.
///
/// The call must be `Get`, `Head`, `Post` or `PostForm` of `net/http`, or the method `Do`,
/// `Get`, `Head`, `Post` or `PostForm` of `http.DefaultClient` or of a variable declared in
/// the file as an `http.Client` or a pointer to one, and its first result must go to a
/// local variable. The function must not call `Close` on the body of that variable, and the
/// variable must not leave the function: a response that is returned, stored or passed to
/// another function, or whose body is passed to a function other than one that only reads
/// it, such as `io.ReadAll`, may be closed elsewhere.
pub(crate) struct ResponseBodyNotClosed(RuleInfo);

impl ResponseBodyNotClosed {
    pub(crate) fn new() -> Self {
        Self(info(
            "response-body-not-closed",
            Tier::Recommended,
            Level::Warning,
            &["bug", "resources"],
            "the body of an HTTP response is never closed, which keeps its connection from being reused",
        ))
    }
}

impl Default for ResponseBodyNotClosed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ResponseBodyNotClosed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.imports(&["net/http"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut names = Names::default();
        for acquired in acquisitions(cx, &scopes) {
            if !requests(&scopes, acquired.call) {
                continue;
            }
            let uses = uses(&scopes, &mut names, acquired.function, acquired.target);
            if uses.escapes
                || uses.escaped_fields.contains(&&b"Body"[..])
                || uses.field_methods.contains(&(&b"Body"[..], &b"Close"[..]))
            {
                continue;
            }
            let name = String::from_utf8_lossy(acquired.name.text()).into_owned();
            cx.report(acquired.call, format!("the body of `{name}` is never closed"))
                .note(format!(
                    "close it when done, usually with `defer {name}.Body.Close()` after the error check"
                ))
                .emit();
        }
    }
}

/// Whether a call sends an HTTP request and returns the response.
fn requests(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
    const METHODS: [&[u8]; 5] = [b"Do", b"Get", b"Head", b"Post", b"PostForm"];
    if let Some((package, function)) = called(scopes, call) {
        return package == b"net/http" && METHODS[1..].contains(&function);
    }
    let Some((client, method)) = method_call(call) else { return false };
    METHODS.contains(&method) && is_client(scopes, unparen(client))
}

/// Whether an expression is `http.DefaultClient` or a variable declared as an
/// `http.Client` or a pointer to one.
fn is_client(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    if scopes.imported(expr) == Some((b"net/http", b"DefaultClient")) {
        return true;
    }
    if expr.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { ty, value, .. }) = scopes.resolve(expr) else { return false };
    let client_type = |t: SyntaxNode<'_>| {
        let t = if t.kind() == POINTER_TYPE || t.kind() == UNARY_EXPR { t.first_child() } else { Some(t) };
        t.map(unparen).is_some_and(|t| scopes.imported(t) == Some((b"net/http", b"Client")))
    };
    if let Some(ty) = ty {
        return client_type(ty);
    }
    let Some(value) = value.map(unparen) else { return false };
    let literal = if value.kind() == UNARY_EXPR { value.first_child().map(unparen) } else { Some(value) };
    literal.filter(|l| l.kind() == COMPOSITE_LIT).and_then(SyntaxNode::first_child).is_some_and(client_type)
}
