use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSERT_STMT, BANG_EQ, CALL_EXPR, COMPARE_EXPR, EQ_EQ, FLOAT, INT, LITERAL, STRING_LIT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::api::{Args, method_call};
use crate::syntax::{plain_string, unparen};

use super::info;

/// `assertEqual("1", 1)` and `assert b"x" == "x"` compare values of types that are never equal
/// in Python, so the equality check always fails and the inequality check always passes. The
/// literal on one side was usually written in the wrong form.
pub(crate) struct AssertionLiteralTypeMismatch(RuleInfo);

impl AssertionLiteralTypeMismatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-literal-type-mismatch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a test compares a string literal with a number literal, or text with bytes, which are never equal",
        ))
    }
}

impl Default for AssertionLiteralTypeMismatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionLiteralTypeMismatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("assert") {
            return;
        }
        let mut pairs: Vec<(SyntaxNode<'_>, SyntaxNode<'_>, SyntaxNode<'_>)> = Vec::new();
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method)) = method_call(call) else { continue };
            if receiver.text() != b"self" || !matches!(method, b"assertEqual" | b"assertNotEqual") {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            if let [a, b, ..] = args.positional.as_slice() {
                pairs.push((call, *a, *b));
            }
        }
        for stmt in cx.nodes_of(ASSERT_STMT) {
            let Some(test) = stmt.first_child().map(unparen).filter(|t| t.kind() == COMPARE_EXPR) else {
                continue;
            };
            let ops = test.child_tokens().filter(|t| t.kind() == EQ_EQ || t.kind() == BANG_EQ).count();
            let parts: Vec<_> = test.children().collect();
            if ops == 1 && parts.len() == 2 {
                pairs.push((test, parts[0], parts[1]));
            }
        }
        for (at, a, b) in pairs {
            if let (Some(x), Some(y)) = (kind_of(a), kind_of(b))
                && x != y
            {
                cx.report(at, format!("{x} and {y} are never equal")).emit();
            }
        }
    }
}

/// What a literal is, for the kinds that are never equal to each other.
fn kind_of(expr: tx0_syntax::SyntaxNode<'_>) -> Option<&'static str> {
    let expr = unparen(expr);
    if expr.kind() == STRING_LIT {
        return plain_string(expr).map(|bytes| if bytes { "bytes" } else { "a string" });
    }
    if expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == INT || t.kind() == FLOAT) {
        return Some("a number");
    }
    None
}
