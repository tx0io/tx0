use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARG, ARG_LIST, ASSIGN_EXPR, IDENT, INT_LITERAL, LITERAL, OBJECT_CREATION};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{calls_named, enclosing_body, operation, unparen};
use crate::types::{type_child, type_text};

/// RSA and DSA keys of 1024 bits and less can be factored with the means of a determined
/// attacker. 2048 bits is the accepted minimum. The sizes checked are literal arguments of
/// `new RSACryptoServiceProvider(n)`, `RSA.Create(n)`, `new DSACryptoServiceProvider(n)` and
/// assignments of literals to `KeySize`.
pub(crate) struct ShortRsaKey(RuleInfo);

impl ShortRsaKey {
    pub(crate) fn new() -> Self {
        Self(info(
            "short-rsa-key",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-326"],
            "an RSA or DSA key shorter than 2048 bits is created",
        ))
    }
}

impl Default for ShortRsaKey {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShortRsaKey {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let report = |cx: &mut Context<'_>, node: SyntaxNode<'_>, bits: i64| {
            cx.report(node, format!("a key of {bits} bits is too short; use at least 2048")).emit();
        };
        for creation in cx.nodes_of(OBJECT_CREATION) {
            let Some(simple) = created(creation) else { continue };
            if !matches!(
                simple.as_str(),
                "RSACryptoServiceProvider" | "DSACryptoServiceProvider" | "RSACng" | "DSACng"
            ) {
                continue;
            }
            let Some(first) = creation
                .child(ARG_LIST)
                .and_then(|a| a.children().find(|c| c.kind() == ARG))
                .and_then(tx0_syntax::SyntaxNode::first_child)
            else {
                continue;
            };
            if let Some(bits) = int_value(first).filter(|b| *b < 2048) {
                report(cx, first, bits);
            }
        }
        for call in calls_named(cx, &["Create"]) {
            if !call.receiver_is(&["RSA", "DSA", "System.Security.Cryptography.RSA"]) {
                continue;
            }
            if let Some((arg, bits)) =
                call.arguments().next().and_then(|a| int_value(a).map(|b| (a, b))).filter(|(_, b)| *b < 2048)
            {
                report(cx, arg, bits);
            }
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            let target = op
                .left
                .child_tokens()
                .filter(|t| t.kind() == IDENT)
                .last()
                .map_or_else(|| op.left.text().to_vec(), |t| t.text().to_vec());
            if op.operator == "=" && target == b"KeySize" {
                let crypto = enclosing_body(assign)
                    .is_some_and(|b| b.text().windows(3).any(|w| w == b"RSA" || w == b"DSA"));
                if let Some(bits) = int_value(op.right).filter(|b| *b < 2048 && crypto) {
                    report(cx, op.right, bits);
                }
            }
        }
    }
}

/// The simple name of the type an object creation creates: `MD5CryptoServiceProvider` for
/// `new System.Security.Cryptography.MD5CryptoServiceProvider()`.
fn created(creation: SyntaxNode<'_>) -> Option<String> {
    let name = type_text(type_child(creation)?);
    let simple = name.rsplit('.').next().unwrap_or(&name);
    Some(simple.split('<').next().unwrap_or(simple).to_owned())
}

/// The value of an integer literal, underscores allowed.
fn int_value(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    let token = expr.first_token()?;
    if expr.kind() != LITERAL || token.kind() != INT_LITERAL {
        return None;
    }
    String::from_utf8_lossy(token.text()).replace('_', "").parse().ok()
}
