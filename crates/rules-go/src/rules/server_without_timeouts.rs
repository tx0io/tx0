use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, COMPOSITE_LIT, IDENT, KEYED_ELEMENT, LITERAL_VALUE, NAME, SELECTOR_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{called, unparen};

/// `http.ListenAndServe(addr, h)` serves with an `http.Server` whose timeouts are all zero,
/// so a client that sends its request headers one byte at a time holds a connection and a
/// goroutine for as long as it likes, and enough such clients exhaust the server. An
/// `http.Server` with `ReadHeaderTimeout`, or `ReadTimeout`, set bounds that.
///
/// Reported are calls of `ListenAndServe` and `ListenAndServeTLS` of `net/http`, resolved
/// through the imports, and composite literals of `http.Server` that set neither
/// `ReadHeaderTimeout` nor `ReadTimeout`, unless the file assigns one of those fields
/// elsewhere. Servers in tests are reported like others.
pub(crate) struct ServerWithoutTimeouts(RuleInfo);

impl ServerWithoutTimeouts {
    pub(crate) fn new() -> Self {
        Self(info(
            "server-without-timeouts",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-400"],
            "an HTTP server is started without a timeout for reading requests",
        ))
    }
}

impl Default for ServerWithoutTimeouts {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ServerWithoutTimeouts {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR, COMPOSITE_LIT]).imports(&["net/http"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((b"net/http", function @ (b"ListenAndServe" | b"ListenAndServeTLS"))) =
                called(&scopes, call)
            else {
                continue;
            };
            let function = String::from_utf8_lossy(function);
            cx.report(call, format!("`http.{function}` serves without a timeout for reading requests"))
                .note("start an `http.Server` with `ReadHeaderTimeout` set instead")
                .emit();
        }
        let assigned_elsewhere = cx.nodes_of(SELECTOR_EXPR).any(|s| {
            s.child_token(IDENT).is_some_and(|t| matches!(t.text(), b"ReadHeaderTimeout" | b"ReadTimeout"))
        });
        if assigned_elsewhere {
            return;
        }
        for literal in cx.nodes_of(COMPOSITE_LIT) {
            let Some(ty) = literal.first_child().map(unparen) else { continue };
            if scopes.imported(ty) != Some((b"net/http", b"Server")) {
                continue;
            }
            let keys = literal
                .child(LITERAL_VALUE)
                .into_iter()
                .flat_map(tx0_syntax::SyntaxNode::children)
                .filter(|e| e.kind() == KEYED_ELEMENT);
            let bounded = keys
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .any(|k| k.kind() == NAME && matches!(k.text(), b"ReadHeaderTimeout" | b"ReadTimeout"));
            if !bounded {
                cx.report(literal, "this `http.Server` has no timeout for reading requests")
                    .note("set `ReadHeaderTimeout`, or `ReadTimeout`")
                    .emit();
            }
        }
    }
}
