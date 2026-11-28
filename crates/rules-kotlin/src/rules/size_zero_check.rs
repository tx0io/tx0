use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.size == 0` and `name.length > 0` say `items.isEmpty()` and `name.isNotEmpty()` in
/// more words, and `count()` may walk a whole sequence to answer.
pub(crate) struct SizeZeroCheck(RuleInfo);

impl SizeZeroCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "size-compared-with-zero",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`size`, `length` or `count()` is compared with zero instead of using `isEmpty()`",
        ))
    }
}

impl Default for SizeZeroCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SizeZeroCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            let Some((left, right)) = operands(node) else { continue };
            let (measured, zero, flipped) = if int_value(right) == Some(0) {
                (left, right, false)
            } else if int_value(left) == Some(0) {
                (right, left, true)
            } else {
                continue;
            };
            let _ = zero;
            let measured = unparen(measured);
            let sized = match measured.kind() {
                DOT_EXPR => measured.last_token().is_some_and(|t| matches!(token_text(t), "size" | "length")),
                CALL_EXPR => Call::of(measured).is_some_and(|c| {
                    c.name() == Some("count")
                        && c.arg_count() == 0
                        && c.lambdas().is_empty()
                        && c.receiver().is_some()
                }),
                _ => false,
            };
            if !sized {
                continue;
            }
            let empty = match (op.kind(), flipped) {
                (EQ2, _) | (LT_EQ, false) | (GT_EQ, true) => true,
                (NEQ, _) | (GT, false) | (LT, true) => false,
                _ => continue,
            };
            let suggestion = if empty { "isEmpty()" } else { "isNotEmpty()" };
            cx.report(node, format!("`{}` tests for emptiness", one_line(node)))
                .note(format!("use `{suggestion}`"))
                .emit();
        }
    }
}
