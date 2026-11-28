use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{ARG_LIST, ARRAY_INIT, NEW_ARRAY_EXPR};
use tx0_syntax::SyntaxNode;

use super::support::{initializer, is_string_literal, news_of};
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// A salt makes the hashes of equal passwords differ, so that one precomputed table does
/// not crack them all. A salt written in the source is the same for every password and
/// every installation, which gives that protection up (CWE-760). It should come from a
/// `SecureRandom` and be stored with the hash.
///
/// Reported is a `PBEKeySpec` or `PBEParameterSpec` whose salt is a string literal turned
/// into bytes, an array written in the code, or a variable initialized with one of these.
pub(crate) struct ConstantSalt(RuleInfo);

impl ConstantSalt {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-salt",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-760"],
            "a password is hashed with a salt written in the code",
        ))
    }
}

impl Default for ConstantSalt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantSalt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR]).tokens(&["PBEKeySpec", "PBEParameterSpec"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for new in news_of(cx, &["PBEKeySpec", "PBEParameterSpec"]) {
            let args: Vec<_> = new.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
            let salt = if new.text().starts_with(b"new PBEKeySpec") { args.get(1) } else { args.first() };
            let Some(salt) = salt.copied() else { continue };
            let target = match scopes.variable_of(salt) {
                Some(var) => initializer(var.node),
                None => Some(salt),
            };
            if target.is_some_and(constant_bytes) {
                found.push((salt, "this salt is written in the code, so every password gets the same one"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}

/// Whether an expression is a byte array written in the code: `"...".getBytes(...)` or an
/// array with an initializer of literals.
fn constant_bytes(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if let Some(call) = Call::of(expr) {
        return call.named("getBytes") && call.receiver.is_some_and(is_string_literal);
    }
    let init = if expr.kind() == NEW_ARRAY_EXPR { expr.child(ARRAY_INIT) } else { Some(expr) };
    init.is_some_and(|i| {
        i.kind() == ARRAY_INIT
            && i.first_child().is_some()
            && i.children().all(|c| {
                unparen(c).kind() == tx0_java::kind::LITERAL || unparen(c).kind() == tx0_java::kind::CAST_EXPR
            })
    })
}
