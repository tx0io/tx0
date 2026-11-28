use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `for (i in 0..items.size)` includes `items.size`, which is not an index, so `items[i]`
/// throws on the last round. `items.indices`, `0 until items.size` or `0..<items.size` stop at
/// the last index. Reported for loops whose range ends at `.size`, `.length` or `.count()`.
pub(crate) struct RangePastLastIndex(RuleInfo);

impl RangePastLastIndex {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-past-last-index",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop runs from 0 up to and including the size, one past the last index",
        ))
    }
}

impl Default for RangePastLastIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RangePastLastIndex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(FOR_STMT) {
            let close = node.child_token(R_PAREN).map_or(u32::MAX, |t| t.text_range().start);
            let Some(range) =
                node.children().find(|c| c.kind() != PARAM && c.text_range().end <= close).map(unparen)
            else {
                continue;
            };
            if range.kind() != BINARY_EXPR || operator(range).is_none_or(|op| op.kind() != RANGE) {
                continue;
            }
            let Some((start, end)) = operands(range) else { continue };
            if int_value(start) != Some(0) {
                continue;
            }
            let end = unparen(end);
            let sized = match end.kind() {
                DOT_EXPR => end.last_token().is_some_and(|t| matches!(token_text(t), "size" | "length")),
                CALL_EXPR => Call::of(end).is_some_and(|c| {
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
            cx.report(
                range,
                format!("`{}` includes `{}`, one past the last index", one_line(range), one_line(end)),
            )
            .note("use `indices`, `until` or `..<` to stop at the last index")
            .emit();
        }
    }
}
