use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ATTRIBUTE_EXPR, BANG_EQ, CALL_EXPR, COMPARE_EXPR, EQ_EQ, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::api::{callee, sole_value};
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `if hmac.new(key, body, sha256).hexdigest() == signature:`: `==` on strings and bytes
/// stops at the first byte that differs, so the time it takes tells an attacker how much
/// of a forged signature is right, and lets them find it byte by byte (CWE-208).
/// `hmac.compare_digest` takes the same time whatever the input.
///
/// Reported are `==` and `!=` with the `digest()` or `hexdigest()` of an `hmac.new(...)`
/// object, or the result of `hmac.digest(...)`, on one side, directly or through a
/// variable bound once to it. Test files are left alone.
pub(crate) struct DigestComparedWithEquals(RuleInfo);

impl DigestComparedWithEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "digest-compared-with-equals",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-208"],
            "an HMAC signature is compared with `==`, whose time depends on how many leading bytes match",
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
        Triggers::nodes(&[COMPARE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("hmac") || cx.in_test_file() {
            return;
        }
        let mut scopes = None;
        let mut found = Vec::new();
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let elements: Vec<Element<'_>> = compare.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(op) = *element else { continue };
                if op.kind() != EQ_EQ && op.kind() != BANG_EQ {
                    continue;
                }
                let left = elements[..at].iter().rev().find_map(|e| e.into_node());
                let right = elements[at + 1..].iter().find_map(|e| e.into_node());
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if left.into_iter().chain(right).any(|n| is_hmac_digest(scopes, n, 0)) {
                    found.push(compare);
                    break;
                }
            }
        }
        for compare in found {
            cx.report(compare, "this compares an HMAC signature with `==`, which leaks through its timing")
                .note("compare with `hmac.compare_digest`, which takes the same time for every input")
                .emit();
        }
    }
}

fn is_hmac_digest(scopes: &Scopes<'_>, node: SyntaxNode<'_>, depth: u8) -> bool {
    let node = unparen(node);
    if node.kind() == NAME && depth < 2 {
        return sole_value(scopes, node).is_some_and(|v| is_hmac_digest(scopes, v, depth + 1));
    }
    if node.kind() != CALL_EXPR {
        return false;
    }
    let Some(target) = node.first_child().map(unparen) else { return false };
    if callee(scopes, node).is_some_and(|q| q == "hmac.digest") {
        return true;
    }
    if target.kind() != ATTRIBUTE_EXPR
        || !matches!(target.last_token().map(tx0_syntax::SyntaxToken::text), Some(b"digest" | b"hexdigest"))
    {
        return false;
    }
    let Some(receiver) = target.first_child().map(unparen) else { return false };
    let receiver =
        if receiver.kind() == NAME && depth < 2 { sole_value(scopes, receiver) } else { Some(receiver) };
    receiver.is_some_and(|r| {
        let r = unparen(r);
        r.kind() == CALL_EXPR && callee(scopes, r).is_some_and(|q| q == "hmac.new" || q == "hmac.HMAC")
    })
}
