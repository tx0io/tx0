use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, CALL_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{one_line, operator, unparen};

/// `err == errors.New("not found")`: every call of `errors.New` or `fmt.Errorf` returns a
/// new error, which no other error equals, so the comparison is always false, or always
/// true with `!=`. The error to compare with is a variable made once, or `errors.Is` asks
/// the question that was meant.
///
/// The callee must be `New` of the package `errors` or `Errorf` of `fmt`, resolved through
/// the imports of the file.
pub(crate) struct CompareNewError(RuleInfo);

impl CompareNewError {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-new-error",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an error is compared with a newly made one, which never equals it",
        ))
    }
}

impl Default for CompareNewError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareNewError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(expr) else { continue };
            if op != EQ_EQ && op != BANG_EQ {
                continue;
            }
            let calls: Vec<SyntaxNode<'_>> =
                expr.children().map(unparen).filter(|n| n.kind() == CALL_EXPR).collect();
            if calls.is_empty() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(call) = calls.into_iter().find(|c| makes_error(scopes, *c)) else { continue };
            let always = if op == EQ_EQ { "false" } else { "true" };
            let callee = call.first_child().map(|c| one_line(cx, c)).unwrap_or_default();
            cx.report(expr, format!("this comparison is always {always}: `{callee}` makes a new error"))
                .label(call, "a new error, equal to no other")
                .note("compare with an error variable made once, or use `errors.Is`")
                .emit();
        }
    }
}

/// Whether a call is `errors.New(...)` or `fmt.Errorf(...)`.
fn makes_error(scopes: &Scopes<'_>, call: SyntaxNode<'_>) -> bool {
    let Some(callee) = call.first_child().map(unparen) else { return false };
    matches!(scopes.imported(callee), Some((b"errors", b"New") | (b"fmt", b"Errorf")))
}
