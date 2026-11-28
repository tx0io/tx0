use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{self, Decl, DeclKind, Scopes, Target};
use crate::syntax::{arguments, called, method_call, unparen};

/// `w.Write(debug.Stack())` in an HTTP handler: a stack trace tells a client the names of
/// functions and files, the versions of libraries and sometimes values from memory, which
/// helps whoever looks for a way in. It belongs in the server's log; the client gets a
/// short message.
///
/// Reported are calls of `debug.Stack` of `runtime/debug`, at any depth, in the arguments
/// of a call that writes to a parameter declared as `http.ResponseWriter`: a method
/// `Write` or `WriteString` on it, `http.Error`, or `fmt.Fprint`, `Fprintf`, `Fprintln`
/// and `io.WriteString` with it as the first argument.
pub(crate) struct GoroutineDumpInResponse(RuleInfo);

impl GoroutineDumpInResponse {
    pub(crate) fn new() -> Self {
        Self(info(
            "goroutine-dump-in-response",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-209"],
            "a stack trace is written into an HTTP response",
        ))
    }
}

impl Default for GoroutineDumpInResponse {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GoroutineDumpInResponse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["runtime/debug"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"runtime/debug") || !scope::imports(tree, b"net/http") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if called(&scopes, call) != Some((b"runtime/debug", b"Stack")) {
                continue;
            }
            let writes = call
                .ancestors()
                .filter(|a| a.kind() == CALL_EXPR)
                .any(|outer| writes_response(&scopes, outer));
            if !writes {
                continue;
            }
            cx.report(call, "a stack trace is sent to the client")
                .note("log the trace on the server and send a short message")
                .emit();
        }
    }
}

/// Whether a call writes to a response writer parameter.
fn writes_response(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
    if let Some((receiver, b"Write" | b"WriteString")) = method_call(call)
        && response_writer(scopes, receiver)
    {
        return true;
    }
    match called(scopes, call) {
        Some(
            (b"net/http", b"Error")
            | (b"fmt", b"Fprint" | b"Fprintf" | b"Fprintln")
            | (b"io", b"WriteString"),
        ) => arguments(call).first().is_some_and(|w| response_writer(scopes, *w)),
        _ => false,
    }
}

fn response_writer(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let name = unparen(name);
    if name.kind() != NAME {
        return false;
    }
    let Target::Decl(Decl { kind: DeclKind::Param, ty: Some(ty), .. }) = scopes.resolve(name) else {
        return false;
    };
    scopes.imported(ty) == Some((b"net/http", b"ResponseWriter"))
}
