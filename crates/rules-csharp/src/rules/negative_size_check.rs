use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, IDENT, INVOCATION_EXPR, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, asserted, one_line, operation, unparen};
use crate::types::{is_array, type_of};

/// `items.Count < 0` is always false and `text.Length >= 0` always true: sizes are never
/// negative. The intent was usually `== 0` or `> 0`.
pub(crate) struct NegativeSizeCheck(RuleInfo);

impl NegativeSizeCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "negative-size-check",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `Count` or `Length` is tested for being negative, which it never is",
        ))
    }
}

impl Default for NegativeSizeCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegativeSizeCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let (size, zero, result) = match op.operator {
                "<" => (op.left, op.right, "false"),
                ">=" => (op.left, op.right, "true"),
                ">" => (op.right, op.left, "false"),
                "<=" => (op.right, op.left, "true"),
                _ => continue,
            };
            if zero.text() != b"0" || !is_size(size) || asserted(expr) {
                continue;
            }
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`{shown}` is always {result}: sizes are never negative")).emit();
        }
    }
}

/// Whether an expression reads `.Count`, `.Length`, `.LongLength` or calls `Count()`.
fn is_size(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let last =
        |n: SyntaxNode<'_>| n.child_tokens().filter(|t| t.kind() == IDENT).last().map(|t| t.text().to_vec());
    match expr.kind() {
        k if k == MEMBER_ACCESS => {
            last(expr).is_some_and(|n| n == b"Count" || n == b"Length" || n == b"LongLength")
                && expr.first_child().and_then(type_of).is_some_and(|t| sized(&t))
        }
        k if k == INVOCATION_EXPR => {
            Call::of(expr).is_some_and(|c| c.named("Count") && c.arg_count() == 0 && c.receiver.is_some())
        }
        _ => false,
    }
}

/// Whether a type's `Count` or `Length` is a size: arrays, strings and the collections of
/// the standard library.
fn sized(ty: &str) -> bool {
    let base = ty.split('<').next().unwrap_or(ty);
    is_array(ty)
        || matches!(
            base,
            "string"
                | "List"
                | "IList"
                | "ICollection"
                | "IReadOnlyList"
                | "IReadOnlyCollection"
                | "Dictionary"
                | "HashSet"
                | "Queue"
                | "Stack"
                | "Span"
                | "ReadOnlySpan"
                | "Memory"
                | "ReadOnlyMemory"
                | "StringBuilder"
                | "ImmutableArray"
                | "ArraySegment"
        )
}
