use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG_LIST, ASSIGN_EXPR, OBJECT_CREATION};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, is_string_literal, operation, unparen};
use crate::types::{type_child, type_text};

use super::info;

/// A key written in the source is in every copy of the program and its history, and cannot
/// be rotated without a release. Keys belong in a secret store or configuration. The rule
/// reports the bytes of a string literal assigned to a `Key` property or passed to
/// `SymmetricSecurityKey` or an `HMAC...` constructor.
pub(crate) struct LiteralCryptoKey(RuleInfo);

impl LiteralCryptoKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-crypto-key",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-321"],
            "a cryptographic key is made from a string literal in the code",
        ))
    }
}

impl Default for LiteralCryptoKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralCryptoKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Key", "HMAC"]) {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator == "="
                && (op.left.text() == b"Key" || op.left.text().ends_with(b".Key"))
                && literal_bytes(op.right)
            {
                cx.report(op.right, "the key is made from a literal in the code").emit();
            }
        }
        for new in cx.nodes_of(OBJECT_CREATION) {
            let Some(ty) = type_child(new).map(type_text) else { continue };
            if !(ty.ends_with("SymmetricSecurityKey") || ty.starts_with("HMAC")) {
                continue;
            }
            let first = new
                .child(ARG_LIST)
                .and_then(|a| a.children().next())
                .and_then(tx0_syntax::SyntaxNode::first_child);
            if first.is_some_and(literal_bytes) {
                cx.report(new, "the key is made from a literal in the code").emit();
            }
        }
    }
}

fn literal_bytes(expr: SyntaxNode<'_>) -> bool {
    Call::of(unparen(expr)).is_some_and(|c| {
        (c.named("GetBytes") || c.named("FromBase64String"))
            && c.arguments().next().is_some_and(|a| is_string_literal(unparen(a)))
    })
}
