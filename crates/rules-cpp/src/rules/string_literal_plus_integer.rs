use tx0_cpp::kind::{BINARY_EXPR, CHAR_LITERAL, INT_LITERAL, LITERAL, PLUS, STRING_LITERAL};

use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::decl_type;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `"id: " + n` is pointer arithmetic on the literal: it skips `n` characters and reads past
/// the end for larger values. Building text from a number takes `std::to_string`, a stream or
/// `std::format`.
pub(crate) struct StringLiteralPlusInteger(RuleInfo);

impl StringLiteralPlusInteger {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-literal-plus-integer",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an integer is added to a string literal, which moves the pointer into the literal instead of appending a number",
        ))
    }
}

impl Default for StringLiteralPlusInteger {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringLiteralPlusInteger {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('"') {
            return;
        }
        let scopes = Scopes::of(cx);
        let is_string = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == STRING_LITERAL)
        };
        let is_integer = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            (n.kind() == LITERAL
                && n.first_token().is_some_and(|t| t.kind() == INT_LITERAL || t.kind() == CHAR_LITERAL))
                || scopes
                    .decl_of(n)
                    .and_then(|d| decl_type(&scopes, &d))
                    .is_some_and(|t| t.derived.is_empty() && t.is_integer_or_pointer())
        };
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == PLUS) else { continue };
            if !((is_string(op.left) && is_integer(op.right)) || (is_integer(op.left) && is_string(op.right)))
            {
                continue;
            }
            cx.report(expr, "an integer is added to a string literal, which offsets the pointer")
                .note("convert the number with `std::to_string`, or use a stream or `std::format`")
                .emit();
        }
    }
}
