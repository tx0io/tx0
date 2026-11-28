use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BINARY_EXPR, MEMBER_ACCESS};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{int_value, is_null, one_line, operation, same_tokens, string_value, unparen};

use super::info;

/// `s == null || s == ""` and `s == null || s.Length == 0` are `string.IsNullOrEmpty(s)`;
/// the negated forms with `!=` and `&&` are `!string.IsNullOrEmpty(s)`. The call says the
/// intent in one name.
pub(crate) struct NullOrEmptyWrittenOut(RuleInfo);

impl NullOrEmptyWrittenOut {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-or-empty-written-out",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a string is tested for `null` and then for emptiness by hand, which `string.IsNullOrEmpty` does",
        ))
    }
}

impl Default for NullOrEmptyWrittenOut {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullOrEmptyWrittenOut {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["null"]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let (null_op, empty_op) = match op.operator {
                "||" => ("==", "=="),
                "&&" => ("!=", "!="),
                _ => continue,
            };
            let Some(tested) = null_tested(op.left, null_op) else { continue };
            if empty_tested(op.right, empty_op).is_some_and(|e| same_tokens(e, tested)) {
                let shown = one_line(cx, tested);
                cx.report(expr, format!("`{shown}` is tested for null and empty by hand"))
                    .note("use `string.IsNullOrEmpty`")
                    .emit();
            }
        }
    }
}

fn null_tested<'a>(expr: SyntaxNode<'a>, operator: &str) -> Option<SyntaxNode<'a>> {
    let op = operation(unparen(expr))?;
    if op.operator != operator {
        return None;
    }
    if is_null(op.right) {
        Some(op.left)
    } else if is_null(op.left) {
        Some(op.right)
    } else {
        None
    }
}

fn empty_tested<'a>(expr: SyntaxNode<'a>, operator: &str) -> Option<SyntaxNode<'a>> {
    let op = operation(unparen(expr))?;
    if op.operator != operator {
        return None;
    }
    if string_value(op.right).is_some_and(|s| s.is_empty()) {
        return Some(op.left);
    }
    let length = unparen(op.left);
    if int_value(op.right) == Some(0) && length.kind() == MEMBER_ACCESS && length.text().ends_with(b".Length")
    {
        return length.first_child();
    }
    None
}
