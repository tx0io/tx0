use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, DO_STMT, FOR_IN_STMT, FOR_OF_STMT, FOR_STMT, IF_STMT, WHILE_STMT};

use super::info;

/// Without braces, only the first statement after `if (...)` or a loop head is its body. A
/// second statement indented the same way looks like part of the body but runs
/// unconditionally, the mistake behind several well-known security bugs.
///
/// Reported are statements that follow a braceless body written on its own line and start
/// in the same column as that body.
pub(crate) struct MisleadingIndentation(RuleInfo);

impl MisleadingIndentation {
    pub(crate) fn new() -> Self {
        Self(info(
            "misleading-indentation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a statement is indented as if it belonged to the body of an `if` or loop without braces, but runs after it",
        ))
    }
}

impl Default for MisleadingIndentation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MisleadingIndentation {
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
            if head.kind() == IF_STMT && head.children().count() > 2 {
                continue;
            }
            if head.kind() == WHILE_STMT && head.parent().is_some_and(|p| p.kind() == DO_STMT) {
                continue;
            }
            let Some(body) = head.children().last().filter(|b| b.kind() != BLOCK) else { continue };
            let (head_column, head_line) = column(head.text_range().start);
            let (body_column, body_line) = column(body.text_range().start);
            if body_line == head_line || body_column <= head_column {
                continue;
            }
            let Some(next) = head.next_sibling() else { continue };
            let (next_column, next_line) = column(next.text_range().start);
            if next_line != body_line && next_column == body_column {
                cx.report(
                    next,
                    "this statement is indented like the body above, but runs after it unconditionally",
                )
                .emit();
            }
        }
    }
}
