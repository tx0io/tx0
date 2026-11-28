use tx0_cpp::kind::{BINARY_EXPR, EQ2, GT, NEQ};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{MemberCall, text};
use crate::syntax::{operation, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `v.size() == 0` and `v.size() > 0` ask whether the container is empty; `empty()` says so
/// and is constant time for every container. The fix rewrites the comparison; it is offered as
/// unsafe since the object may be of a class without `empty()`.
pub(crate) struct SizeComparedWithZero(RuleInfo);

impl SizeComparedWithZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "size-compared-with-zero",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a container's `size()` or `length()` is compared with zero, where `empty()` says the same directly",
        ))
    }
}

impl Default for SizeComparedWithZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeComparedWithZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("size()") && !cx.text().contains("length()") {
            return;
        }
        let zero = |n: tx0_syntax::SyntaxNode<'_>| {
            unparen(n).kind() == tx0_cpp::kind::LITERAL && unparen(n).text() == b"0"
        };
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let (call, negated) = match (MemberCall::of(unparen(op.left)), MemberCall::of(unparen(op.right)))
            {
                (Some(c), _) if zero(op.right) && [EQ2, NEQ, GT].contains(&op.op()) => (c, op.op() != EQ2),
                (_, Some(c)) if zero(op.left) && (op.op() == EQ2 || op.op() == NEQ) => (c, op.op() != EQ2),
                _ => continue,
            };
            if !matches!(call.name, b"size" | b"length") || call.arguments().is_none_or(|a| !a.is_empty()) {
                continue;
            }
            let object = text(cx, call.object);
            let separator = if cx.text_of(call.call).contains("->") { "->" } else { "." };
            let replacement = format!("{}{object}{separator}empty()", if negated { "!" } else { "" });
            let range = expr.text_range();
            cx.report(expr, format!("this compares the size with zero; `{replacement}` says it directly"))
                .fix(
                    Applicability::Unsafe,
                    format!("write `{replacement}`"),
                    vec![Edit { span: Span::new(range.start, range.end), replacement }],
                )
                .emit();
        }
    }
}
