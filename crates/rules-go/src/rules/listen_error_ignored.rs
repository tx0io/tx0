use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{EXPR_STMT, GO_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{called, method_call, statement_call};

/// `http.ListenAndServe(":8080", mux)` as a statement: the call blocks while the server
/// runs and returns only with an error, such as an address already in use, which nothing
/// reads here, so the program goes on, or ends, without saying why it serves nothing.
///
/// Reported are expression statements and `go` statements that call `http.ListenAndServe`,
/// `http.ListenAndServeTLS`, `http.Serve` or `http.ServeTLS`, or the methods
/// `ListenAndServe`, `ListenAndServeTLS`, `Serve` and `ServeTLS` of a variable declared as
/// an `http.Server`.
pub(crate) struct ListenErrorIgnored(RuleInfo);

impl ListenErrorIgnored {
    pub(crate) fn new() -> Self {
        Self(info(
            "listen-error-ignored",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the error that ends an HTTP server is dropped, so a failure to serve goes unnoticed",
        ))
    }
}

impl Default for ListenErrorIgnored {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether an expression is a variable or parameter declared as an `http.Server` or a
/// pointer to one, or made from a composite literal of it.
fn http_server(scopes: &Scopes<'_>, expr: tx0_syntax::SyntaxNode<'_>) -> bool {
    let expr = crate::syntax::unparen(expr);
    if expr.kind() != tx0_go::kind::NAME {
        return false;
    }
    let crate::scope::Target::Decl(decl) = scopes.resolve(expr) else { return false };
    let server = |ty: tx0_syntax::SyntaxNode<'_>| {
        let ty = if ty.kind() == tx0_go::kind::POINTER_TYPE { ty.first_child().unwrap_or(ty) } else { ty };
        scopes.imported(ty) == Some((b"net/http", b"Server"))
    };
    if decl.ty.is_some_and(server) {
        return true;
    }
    let Some(value) = decl.value.map(crate::syntax::unparen) else { return false };
    let literal = if value.kind() == tx0_go::kind::UNARY_EXPR { value.first_child() } else { Some(value) };
    literal.is_some_and(|l| l.kind() == tx0_go::kind::COMPOSITE_LIT && l.first_child().is_some_and(server))
}

impl Rule for ListenErrorIgnored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"net/http") || !cx.text().contains("Serve") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for kind in [EXPR_STMT, GO_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(call) = statement_call(stmt) else { continue };
                let serves = match called(&scopes, call) {
                    Some((b"net/http", f)) => {
                        matches!(f, b"ListenAndServe" | b"ListenAndServeTLS" | b"Serve" | b"ServeTLS")
                    }
                    Some(_) => false,
                    None => match method_call(call) {
                        Some((server, b"ListenAndServe" | b"ListenAndServeTLS" | b"Serve" | b"ServeTLS")) => {
                            http_server(&scopes, server)
                        }
                        _ => false,
                    },
                };
                if serves {
                    found.push(call);
                }
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for call in found {
            cx.report(call, "the error that stops the server is not checked")
                .note("check it, and treat anything but `http.ErrServerClosed` as a failure")
                .emit();
        }
    }
}
