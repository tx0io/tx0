use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ARROW_FUNCTION, CALL_EXPR, FUNCTION_EXPR, LITERAL, NAME, NAME_REF, NEW_EXPR, OBJECT_EXPR,
    PARAM, PARAM_LIST, TEMPLATE_EXPR, THROW_STMT,
};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{arguments, callee, constant, member, recovered, unparen};

/// `throw "not found"`, `Promise.reject(404)`, `reject({ code: 1 })`: a value that is not
/// an `Error` carries no stack trace, so whoever catches it cannot tell where it came from,
/// and code that reads `error.message` gets `undefined`.
///
/// Reported are literals other than regular expressions, templates, and array and object literals
/// that are thrown, given to `Promise.reject`, or given to the second parameter of a
/// `new Promise` executor. Rejections without a value are left alone.
pub(crate) struct RejectWithNonError(RuleInfo);

impl RejectWithNonError {
    pub(crate) fn new() -> Self {
        Self(info(
            "reject-with-non-error",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a literal is thrown or used to reject a promise, so it carries no stack trace",
        ))
    }
}

impl Default for RejectWithNonError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RejectWithNonError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[THROW_STMT, CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(THROW_STMT) {
            let Some(value) = stmt.first_child().map(unparen) else { continue };
            if not_an_error(value) && !recovered(stmt) {
                cx.report(value, "this throws a value that is not an `Error`")
                    .note("throw `new Error(...)` so that the error has a message and a stack trace")
                    .emit();
            }
        }
        // Both kinds of rejection go through the global `Promise`.
        if !cx.text().contains("Promise") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(value) = arguments(call).first().map(|a| unparen(*a)) else { continue };
            if !not_an_error(value) || recovered(call) {
                continue;
            }
            let Some(target) = callee(call) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let rejects = match member(target) {
                Some((object, "reject")) => scopes.global(object) == Some("Promise"),
                Some(_) => false,
                None => target.kind() == NAME_REF && executor_rejecter(scopes, target),
            };
            if rejects {
                cx.report(value, "this rejects a promise with a value that is not an `Error`")
                    .note("reject with `new Error(...)` so that the error has a message and a stack trace")
                    .emit();
            }
        }
    }
}

fn not_an_error(value: SyntaxNode<'_>) -> bool {
    match value.kind() {
        k if k == LITERAL => constant(value).is_some(),
        k => [TEMPLATE_EXPR, ARRAY_EXPR, OBJECT_EXPR].contains(&k),
    }
}

/// Whether a name refers to the second parameter of the executor of `new Promise`.
fn executor_rejecter(scopes: &Scopes<'_>, name: SyntaxNode<'_>) -> bool {
    let Target::Variable(var) = scopes.resolve(name) else { return false };
    let Some(binding) = scopes.bindings(var).next() else { return false };
    let param = binding.node;
    if param.kind() != PARAM || param.child(NAME).is_none() {
        return false;
    }
    let Some(list) = param.parent().filter(|l| l.kind() == PARAM_LIST) else { return false };
    if list.children().filter(|p| p.kind() == PARAM).nth(1) != Some(param) {
        return false;
    }
    let Some(function) = list.parent().filter(|f| f.kind() == ARROW_FUNCTION || f.kind() == FUNCTION_EXPR)
    else {
        return false;
    };
    let new = function.parent().and_then(tx0_syntax::SyntaxNode::parent).filter(|n| n.kind() == NEW_EXPR);
    new.is_some_and(|n| {
        arguments(n).first().map(|a| unparen(*a)) == Some(function)
            && callee(n).and_then(|c| scopes.global(c)) == Some("Promise")
    })
}
