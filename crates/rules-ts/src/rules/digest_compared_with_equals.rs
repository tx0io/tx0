use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{BINARY_EXPR, CALL_EXPR, NAME, NAME_REF};

use super::info;
use crate::scope::{BindingKind, Scopes, Target};
use crate::syntax::{callee, callee_name, member, operation, unparen};

/// `if (createHmac("sha256", secret).update(body).digest("hex") === signature)`: `===` on
/// strings stops at the first character that differs, so the time it takes tells an
/// attacker how much of a forged signature is right, and lets them find it a character at
/// a time (CWE-208). `crypto.timingSafeEqual` takes the same time whatever the input.
///
/// Reported are `===`, `==`, `!==` and `!=` with the `digest()` of an object made by
/// `createHmac`, through any `update` calls and an optional `toString`, on one side,
/// directly or through a constant initialized with it. Test files are left alone.
pub(crate) struct DigestComparedWithEquals(RuleInfo);

impl DigestComparedWithEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "digest-compared-with-equals",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-208"],
            "an HMAC signature is compared with `===`, whose time depends on how many leading characters match",
        ))
    }
}

impl Default for DigestComparedWithEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DigestComparedWithEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR]).tokens(&["createHmac"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for compare in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(compare) else { continue };
            if !matches!(op.operator, "===" | "==" | "!==" | "!=") {
                continue;
            }
            if is_hmac_digest(&scopes, op.left, 0) || is_hmac_digest(&scopes, op.right, 0) {
                found.push(compare);
            }
        }
        for compare in found {
            cx.report(compare, "this compares an HMAC signature with `===`, which leaks through its timing")
                .note("compare the buffers with `crypto.timingSafeEqual`, after checking that their lengths match")
                .emit();
        }
    }
}

/// Whether an expression is the digest of an HMAC object.
pub(super) fn is_hmac_digest(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, depth: u8) -> bool {
    let expr = unparen(expr);
    if expr.kind() == NAME_REF {
        return depth < 2 && const_value(scopes, expr).is_some_and(|v| is_hmac_digest(scopes, v, depth + 1));
    }
    if expr.kind() != CALL_EXPR {
        return false;
    }
    let Some((object, method)) = callee(expr).and_then(member) else { return false };
    match method {
        "toString" => is_hmac_digest(scopes, object, depth),
        "digest" => made_by(scopes, object, "createHmac", depth),
        _ => false,
    }
}

/// Whether an expression is an object made by a call of `maker`, such as `createHmac`,
/// possibly through `update` calls, which return the same object, and a constant.
pub(super) fn made_by(scopes: &Scopes<'_>, expr: SyntaxNode<'_>, maker: &str, depth: u8) -> bool {
    let mut expr = unparen(expr);
    for _ in 0..16 {
        if expr.kind() == NAME_REF {
            return depth < 2
                && const_value(scopes, expr).is_some_and(|v| made_by(scopes, v, maker, depth + 1));
        }
        if expr.kind() != CALL_EXPR {
            return false;
        }
        if callee_name(expr) == Some(maker) {
            return true;
        }
        let Some((object, "update")) = callee(expr).and_then(member) else { return false };
        expr = unparen(object);
    }
    false
}

/// The initializer of the `const` a name refers to, if it is declared once as a plain name.
pub(super) fn const_value<'a>(scopes: &Scopes<'a>, name: SyntaxNode<'_>) -> Option<SyntaxNode<'a>> {
    let Target::Variable(var) = scopes.resolve(name) else { return None };
    let mut bindings = scopes.bindings(var);
    let (Some(binding), None) = (bindings.next(), bindings.next()) else { return None };
    if binding.kind != BindingKind::Const {
        return None;
    }
    let mut parts = binding.node.children();
    parts.next().filter(|n| n.kind() == NAME)?;
    parts.last().filter(|n| n.kind() != tx0_ts::kind::TYPE_ANNOTATION)
}
