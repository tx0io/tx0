use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_INIT, CLASS_TYPE, LITERAL, NEW_ARRAY_EXPR, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::names_type;
use crate::scope::Scopes;
use crate::strings::is_constant_text;
use crate::syntax::{Call, calls_named, unparen};
use crate::types::is_class;

/// `new SecureRandom("seed".getBytes())` or `random.setSeed(42)` with a constant seed can
/// make a `SecureRandom` produce the same sequence on every run, depending on the provider:
/// the values are then as predictable as the seed in the source (CWE-336). Without a seed,
/// the generator seeds itself from the operating system.
///
/// Reported are constant seeds, integer literals, array literals and the bytes of string
/// literals, given to the `SecureRandom` constructor or to `setSeed` on a `SecureRandom`.
pub(crate) struct SeededSecureRandom(RuleInfo);

impl SeededSecureRandom {
    pub(crate) fn new() -> Self {
        Self(info(
            "seeded-secure-random",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-336"],
            "a `SecureRandom` gets a seed written in the source",
        ))
    }
}

impl Default for SeededSecureRandom {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SeededSecureRandom {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NEW_EXPR, tx0_java::kind::METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for new in cx.nodes_of(NEW_EXPR) {
            let secure =
                new.child(CLASS_TYPE).is_some_and(|t| names_type(&scopes, t, "java.security.SecureRandom"));
            let seed = new.child(tx0_java::kind::ARG_LIST).and_then(|a| a.children().next());
            if let (true, Some(seed)) = (secure, seed) {
                found.push(seed);
            }
        }
        for (_, call) in calls_named(cx, &["setSeed"]) {
            let secure = call.receiver.is_some_and(|r| is_class(&scopes, r, "java.security.SecureRandom"));
            if let (true, true, Some(seed)) = (secure, call.named("setSeed"), call.arguments().next()) {
                found.push(seed);
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for seed in found {
            if constant_seed(seed) {
                cx.report(seed, "this seed is written in the source, so the values can be predicted")
                    .note("leave the seeding to the platform")
                    .emit();
            }
        }
    }
}

fn constant_seed(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == LITERAL || expr.kind() == ARRAY_INIT {
        return true;
    }
    if expr.kind() == NEW_ARRAY_EXPR {
        return expr.child(ARRAY_INIT).is_some();
    }
    Call::of(expr).is_some_and(|c| c.named("getBytes") && c.receiver.is_some_and(is_constant_text))
}
