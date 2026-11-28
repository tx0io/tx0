use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `name === "admin"` or `count === 1000` asks whether two references are the same object.
/// Strings and boxed numbers are shared only sometimes, by interning and caches, so the result
/// depends on how the value was made. `==` compares the values.
pub(crate) struct IdentityOnLiteral(RuleInfo);

impl IdentityOnLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "identity-comparison-with-literal",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`===` compares identity with a literal, whose instances may or may not be shared",
        ))
    }
}

impl Default for IdentityOnLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdentityOnLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            if !matches!(op.kind(), EQ3 | NEQ2) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let literal = |e: SyntaxNode<'_>| {
                let e = unparen(e);
                e.kind() == STRING_TEMPLATE
                    || is_literal(e, &[INT_LITERAL, FLOAT_LITERAL, CHAR_LITERAL, TRUE_KW, FALSE_KW])
            };
            let Some(constant) = [right, left].into_iter().find(|e| literal(*e)) else { continue };
            let equal = if op.kind() == EQ3 { "==" } else { "!=" };
            cx.report(
                node,
                format!(
                    "`{}` compares identity with the literal `{}`",
                    if equal == "==" { "===" } else { "!==" },
                    one_line(constant)
                ),
            )
            .note(format!("use `{equal}` to compare values"))
            .emit();
        }
    }
}
