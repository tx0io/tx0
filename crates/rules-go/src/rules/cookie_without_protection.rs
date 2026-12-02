use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{COMPOSITE_LIT, KEYED_ELEMENT, LITERAL_VALUE, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::unparen;

/// `http.Cookie{Name: "session", Value: id}`: without `Secure`, the browser also sends the
/// cookie over plain HTTP, where anyone on the path can read it; without `HttpOnly`,
/// scripts in the page can read it, so a single injected script steals the session. A
/// cookie that scripts must read, or a site served only over HTTP during development, is
/// a deliberate exception, so the rule is strict.
///
/// A composite literal of `http.Cookie`, or of the session cookie `sessions.Options` of
/// gorilla/sessions, resolved through the imports, is reported when it does not set
/// `Secure`, or `HttpOnly`, to an expression other than `false`. A cookie that a client
/// adds to a request with `AddCookie`, directly or through a variable, is left alone:
/// `Secure` and `HttpOnly` mean something only in a response.
pub(crate) struct CookieWithoutProtection(RuleInfo);

impl CookieWithoutProtection {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "cookie-without-protection",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-614", "cwe-1004"],
            "a cookie is made without `Secure` or without `HttpOnly`",
        );
        info.version = 3;
        Self(info)
    }
}

impl Default for CookieWithoutProtection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CookieWithoutProtection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPOSITE_LIT]).imports(&["net/http", "github.com/gorilla/sessions"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http")
            && !scope::imports(cx.tree(), b"github.com/gorilla/sessions")
        {
            return;
        }
        let scopes = Scopes::of(cx);
        for literal in cx.nodes_of(COMPOSITE_LIT) {
            let Some(ty) = literal.first_child().map(unparen) else { continue };
            let kind = scopes.imported(ty);
            if kind != Some((b"net/http", b"Cookie"))
                && kind != Some((b"github.com/gorilla/sessions", b"Options"))
            {
                continue;
            }
            if sent_by_client(literal) {
                continue;
            }
            let set = |field: &[u8]| {
                literal
                    .child(LITERAL_VALUE)
                    .into_iter()
                    .flat_map(tx0_syntax::SyntaxNode::children)
                    .filter(|e| e.kind() == KEYED_ELEMENT)
                    .any(|e| {
                        let mut parts = e.children();
                        let (Some(key), Some(value)) = (parts.next(), parts.next()) else { return false };
                        key.kind() == NAME && key.text() == field && unparen(value).text() != b"false"
                    })
            };
            let missing: Vec<&str> = [("Secure", set(b"Secure")), ("HttpOnly", set(b"HttpOnly"))]
                .into_iter()
                .filter(|(_, present)| !present)
                .map(|(name, _)| name)
                .collect();
            if missing.is_empty() {
                continue;
            }
            cx.report(literal, format!("this cookie is made without `{}`", missing.join("` and `")))
                .note("`Secure` keeps it off plain HTTP and `HttpOnly` away from scripts")
                .emit();
        }
    }
}

/// Whether a cookie literal is given to `AddCookie`, directly, through `&`, or through the
/// variable it is declared as, which a client does to send it with a request.
fn sent_by_client(literal: tx0_syntax::SyntaxNode<'_>) -> bool {
    use tx0_go::kind::{AMP, ARG_LIST, CALL_EXPR, EXPR_LIST, NAME, SHORT_VAR_DECL, UNARY_EXPR};
    let mut node = literal;
    if let Some(parent) = node.parent().filter(|p| p.kind() == UNARY_EXPR && p.child_token(AMP).is_some()) {
        node = parent;
    }
    let added = |call: tx0_syntax::SyntaxNode<'_>| {
        crate::syntax::method_call(call).is_some_and(|(_, m)| m == b"AddCookie")
    };
    let parent = node.parent();
    if parent.is_some_and(|p| p.kind() == ARG_LIST)
        && parent.and_then(tx0_syntax::SyntaxNode::parent).is_some_and(added)
    {
        return true;
    }
    // `c := &http.Cookie{...}` then `req.AddCookie(c)` in the same function.
    let Some(values) = parent.filter(|p| p.kind() == EXPR_LIST) else { return false };
    let Some(decl) = values.parent().filter(|d| d.kind() == SHORT_VAR_DECL) else { return false };
    let Some(name) =
        decl.first_child().and_then(tx0_syntax::SyntaxNode::first_child).filter(|n| n.kind() == NAME)
    else {
        return false;
    };
    let Some(function) = crate::syntax::enclosing_function(decl) else { return false };
    function.descendants().filter(|c| c.kind() == CALL_EXPR && added(*c)).any(|call| {
        crate::syntax::arguments(call)
            .iter()
            .any(|a| crate::syntax::unparen(*a).kind() == NAME && a.text() == name.text())
    })
}
