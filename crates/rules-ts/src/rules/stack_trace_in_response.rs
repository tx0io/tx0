use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ASSIGN_EXPR, BINARY_EXPR, CALL_EXPR, CONDITIONAL_EXPR, IF_STMT, MEMBER_EXPR, NAME_REF, PARAM, PARAM_LIST,
};

use super::{calls, info};
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{FUNCTIONS, operation};

/// `res.status(500).json({ error: err.stack })`: a stack trace names the files, functions,
/// libraries and versions of the server, and often the query or path that failed, which
/// tells an attacker where to look next (CWE-209). The details belong in the server's log;
/// the client needs a message and perhaps an id to quote.
///
/// Reported are `stack` members of a caught error, or of the first parameter of an Express
/// error handler `(err, req, res, next)`, in the arguments of `send`, `json`, `end` or
/// `write` called on `res`, `reply` or `response` (also after `status(...)`), and in a
/// value assigned to `ctx.body`. Responses under a condition that tests the environment or
/// a debug flag, as `process.env.NODE_ENV !== "production"`, are left alone.
pub(crate) struct StackTraceInResponse(RuleInfo);

impl StackTraceInResponse {
    pub(crate) fn new() -> Self {
        Self(info(
            "stack-trace-in-response",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-209"],
            "the stack trace of an error is sent to the client",
        ))
    }
}

impl Default for StackTraceInResponse {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a name refers to a caught error or to the error parameter of an error handler.
fn error_name(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Target::Variable(var) = scopes.resolve(name) else { return false };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return false };
    match binding.kind {
        BindingKind::Catch => true,
        BindingKind::Parameter => {
            let param = binding.node;
            param.kind() == PARAM
                && param.parent().is_some_and(|list| {
                    list.kind() == PARAM_LIST
                        && list.children().filter(|p| p.kind() == PARAM).count() == 4
                        && list.children().find(|p| p.kind() == PARAM) == Some(param)
                })
        }
        _ => false,
    }
}

/// The `stack` members of errors in an expression.
fn stacks<'a>(scopes: &Scopes<'_>, expr: SyntaxNode<'a>) -> Vec<SyntaxNode<'a>> {
    // `descendants` starts with the node itself.
    expr.descendants()
        .filter(|n| {
            n.kind() == MEMBER_EXPR
                && n.last_token().is_some_and(|t| t.text() == b"stack")
                && n.first_child().is_some_and(|o| o.kind() == NAME_REF && error_name(scopes, o))
        })
        .collect()
}

/// Whether a node runs under a condition that tests the environment or a debug flag.
fn under_debug_check(node: SyntaxNode<'_>) -> bool {
    let words = ["env", "dev", "debug", "prod", "verbose"];
    let mentions = |n: SyntaxNode<'_>| {
        let text = String::from_utf8_lossy(n.text()).to_ascii_lowercase();
        words.iter().any(|w| text.contains(w))
    };
    for ancestor in node.ancestors() {
        if FUNCTIONS.contains(&ancestor.kind()) {
            break;
        }
        let test = match ancestor.kind() {
            k if k == IF_STMT || k == CONDITIONAL_EXPR => ancestor.first_child(),
            k if k == BINARY_EXPR => {
                operation(ancestor).filter(|o| matches!(o.operator, "&&" | "||")).map(|o| o.left)
            }
            _ => None,
        };
        if test.is_some_and(|t| !node.ancestors().any(|a| a == t) && t != node && mentions(t)) {
            return true;
        }
    }
    false
}

/// Whether a call is on the response: its receiver chain starts with `res`, `reply` or
/// `response`.
fn on_response(call: SyntaxNode<'_>) -> bool {
    let mut node = calls::receiver(call);
    while let Some(n) = node {
        if n.kind() == NAME_REF {
            return matches!(n.text(), b"res" | b"reply" | b"response");
        }
        node = if n.kind() == CALL_EXPR { calls::receiver(n) } else { None };
    }
    false
}

impl Rule for StackTraceInResponse {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR, ASSIGN_EXPR]).text(&[".stack"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !cx.text_has(".stack") {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for call in calls::named(cx, &["send", "json", "end", "write"]) {
            if call.kind() != CALL_EXPR || !on_response(call) {
                continue;
            }
            for arg in calls::args(call) {
                found.extend(stacks(&scopes, arg));
            }
        }
        for assignment in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assignment).filter(|o| o.operator == "=") else { continue };
            if calls::path(op.left).is_some_and(|p| p == [&b"ctx"[..], b"body"]) {
                found.extend(stacks(&scopes, op.right));
            }
        }
        found.retain(|s| !under_debug_check(*s));
        for stack in found {
            cx.report(stack, "this stack trace goes to the client and shows how the server is built")
                .note("log the stack on the server and send a plain message, perhaps with an id to quote")
                .emit();
        }
    }
}
