use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, ARRAY_INIT, CLASS_TYPE, LITERAL, NEW_ARRAY_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{calls_named, is_string_literal, news_of};
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `new SecureRandom("seed".getBytes())` or `random.setSeed(42)` on a `SecureRandom` puts a
/// seed written in the code into the generator. Depending on the provider the output is
/// then the same on every run, and anyone who reads the code can predict the keys, tokens
/// and nonces made from it.
pub(crate) struct FixedSeed(RuleInfo);

impl FixedSeed {
    pub(crate) fn new() -> Self {
        Self(info(
            "fixed-secure-seed",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-337"],
            "a `SecureRandom` is seeded with a value written in the code",
        ))
    }
}

impl Default for FixedSeed {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FixedSeed {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in news_of(cx, &["SecureRandom"]) {
            let named = expr
                .child(CLASS_TYPE)
                .and_then(tx0_syntax::SyntaxNode::last_token)
                .is_some_and(|t| t.text() == b"SecureRandom");
            let Some(args) = expr.child(ARG_LIST) else { continue };
            if named && args.children().count() == 1 && args.first_child().is_some_and(constant_seed) {
                found.push(expr);
            }
        }
        for (node, call) in calls_named(cx, &["setSeed"]) {
            let Some(receiver) = call.receiver else { continue };
            let Some(var) = scopes.variable_of(receiver) else { continue };
            let secure = var.ty.is_some_and(|t| {
                t.kind() == CLASS_TYPE && t.last_token().is_some_and(|n| n.text() == b"SecureRandom")
            });
            if secure && call.arg_count() == 1 && call.arguments().next().is_some_and(constant_seed) {
                found.push(node);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for node in found {
            cx.report(node, "a `SecureRandom` is seeded with a constant")
                .note("left unseeded, `SecureRandom` seeds itself from the operating system")
                .emit();
        }
    }
}

/// Whether an expression is a seed written in the code: a number, an array initializer or
/// the bytes of a string literal.
fn constant_seed(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == LITERAL {
        return !is_string_literal(expr);
    }
    if expr.kind() == NEW_ARRAY_EXPR {
        return expr.child(ARRAY_INIT).is_some();
    }
    Call::of(expr).is_some_and(|c| c.named("getBytes") && c.receiver.is_some_and(is_string_literal))
}
