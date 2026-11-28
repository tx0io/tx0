use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, DO_STMT, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, IF_STMT, WHILE_STMT};

use super::info;

/// A body without braces on its own line belongs to the statement above only by its
/// position after the head. Written at the same indentation as the head, it looks like
/// the next statement that always runs.
///
/// Reported are braceless bodies of `if`, `for` and `while` on a line of their own that do
/// not start to the right of the head.
pub(crate) struct UnindentedConditionalBody(RuleInfo);

impl UnindentedConditionalBody {
    pub(crate) fn new() -> Self {
        Self(info(
            "unindented-conditional-body",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the braceless body of an `if` or loop is on the next line but not indented, so it reads as the next statement",
        ))
    }
}

impl Default for UnindentedConditionalBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnindentedConditionalBody {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        let column = |offset: u32| {
            let before = &text[..offset as usize];
            let start = before.rfind('\n').map_or(0, |i| i + 1);
            (before[start..].chars().count(), start)
        };
        let heads: Vec<_> = [IF_STMT, FOR_STMT, FOR_IN_STMT, FOR_OF_STMT, WHILE_STMT]
            .iter()
            .flat_map(|k| cx.nodes_of(*k))
            .collect();
        for head in heads {
            if head.kind() == WHILE_STMT && head.parent().is_some_and(|p| p.kind() == DO_STMT) {
                continue;
            }
            let body = if head.kind() == IF_STMT { head.children().nth(1) } else { head.children().last() };
            let Some(body) = body
                .filter(|b| b.kind() != BLOCK && b.kind() != IF_STMT && b.kind() != tx0_ts::kind::EMPTY_STMT)
            else {
                continue;
            };
            let start = if head.parent().is_some_and(|p| p.kind() == IF_STMT) {
                head.parent().unwrap_or(head)
            } else {
                head
            };
            let (head_column, head_line) = column(start.text_range().start);
            let (body_column, body_line) = column(body.text_range().start);
            if body_line != head_line && body_column <= head_column {
                cx.report(body, "this body is not indented, so it reads as the next statement").emit();
            }
        }
    }
}
