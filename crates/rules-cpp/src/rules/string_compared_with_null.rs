use tx0_cpp::kind::{BINARY_EXPR, EQ2, LITERAL, NAME_REF, NEQ};

use crate::cxx::{string_variable, text};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// The comparison converts the null pointer to a `std::string` with the constructor from
/// `const char *`, which reads address zero. An empty string is tested with `empty()`.
pub(crate) struct StringComparedWithNull(RuleInfo);

impl StringComparedWithNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-compared-with-null",
            Tier::Default,
            Level::Error,
            &["bug", "cwe-476"],
            "a `std::string` is compared with `nullptr`, `NULL` or `0`, which constructs a string from a null pointer",
        ))
    }
}

impl Default for StringComparedWithNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringComparedWithNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let null = |n: tx0_syntax::SyntaxNode<'_>| {
            let n = unparen(n);
            (n.kind() == LITERAL && matches!(n.text(), b"nullptr" | b"0"))
                || (n.kind() == NAME_REF && n.text() == b"NULL")
        };
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == EQ2 || o.op() == NEQ) else { continue };
            let string = if null(op.right) && string_variable(cx, &scopes, op.left) {
                op.left
            } else if null(op.left) && string_variable(cx, &scopes, op.right) {
                op.right
            } else {
                continue;
            };
            let written = text(cx, string);
            cx.report(
                expr,
                format!("`{written}` is compared with a null pointer, which is converted to a string"),
            )
            .note("test for an empty string with `empty()`")
            .emit();
        }
    }
}
