use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ARRAY_CREATION, ASSIGN_EXPR, INITIALIZER_EXPR};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, calls_named, is_string_literal, operation, unparen};

use super::info;

/// The initialization vector makes two encryptions of the same plaintext differ. A fixed IV,
/// such as `new byte[16]` or the bytes of a string literal, gives identical ciphertexts for
/// identical messages and, with some modes, reveals more. A random IV per message, stored
/// with the ciphertext, is the norm. The rule reports such values assigned to an `IV`
/// property or passed as the second argument of `CreateEncryptor`.
pub(crate) struct ConstantInitializationVector(RuleInfo);

impl ConstantInitializationVector {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-initialization-vector",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-329"],
            "a cipher gets an initialization vector that is all zeros or derived from a literal, so equal messages encrypt equally",
        ))
    }
}

impl Default for ConstantInitializationVector {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantInitializationVector {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["IV", "CreateEncryptor"]) {
            return;
        }
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign) else { continue };
            if op.operator == "="
                && (op.left.text() == b"IV" || op.left.text().ends_with(b".IV"))
                && fixed(op.right)
            {
                cx.report(op.right, "the initialization vector is a constant")
                    .note("generate a random IV for every message")
                    .emit();
            }
        }
        for call in calls_named(cx, &["CreateEncryptor"]) {
            if let Some(iv) = call.arguments().nth(1)
                && fixed(iv)
            {
                cx.report(iv, "the initialization vector is a constant")
                    .note("generate a random IV for every message")
                    .emit();
            }
        }
    }
}

/// Whether an expression is an array created empty, or the bytes of a string literal.
fn fixed(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == ARRAY_CREATION {
        return expr.child(INITIALIZER_EXPR).is_none();
    }
    Call::of(expr).is_some_and(|c| {
        c.named("GetBytes") && c.arguments().next().is_some_and(|a| is_string_literal(unparen(a)))
    })
}
