use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// ```kotlin
/// if (ready)
///     start()
///     report()
/// ```
///
/// Only `start()` belongs to the `if`; `report()` always runs, whatever the indentation
/// suggests. Reported is the statement after an `if` without braces and without `else` that
/// starts in the column of the branch.
pub(crate) struct MisleadingIndentation(RuleInfo);

impl MisleadingIndentation {
    pub(crate) fn new() -> Self {
        Self(info(
            "misleading-if-indentation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a statement after an `if` without braces is indented like the `if` branch, but runs unconditionally",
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
        let source = cx.text();
        let mut found = Vec::new();
        for node in cx.nodes_of(IF_EXPR) {
            let (Some(then), otherwise) = if_branches(node) else { continue };
            if otherwise.is_some() || then.kind() == BLOCK || !is_discarded(node) {
                continue;
            }
            let Some(next) = node.next_sibling() else { continue };
            let if_start = node.text_range().start as usize;
            let then_start = then.text_range().start as usize;
            let next_start = next.text_range().start as usize;
            let (Some(if_to_then), Some(then_to_next)) =
                (source.get(if_start..then_start), source.get(then_start..next_start))
            else {
                continue;
            };
            if !if_to_then.contains('\n') || !then_to_next.contains('\n') {
                continue;
            }
            let (if_column, then_column) = (column(source, if_start), column(source, then_start));
            if then_column <= if_column || column(source, next_start) != then_column {
                continue;
            }
            found.push(next);
        }
        for next in found {
            cx.report(next, "this statement is indented as part of the `if` above, but always runs")
                .note("add braces around the `if` branch, or fix the indentation")
                .emit();
        }
    }
}

/// The column of an offset, in bytes from the start of its line.
fn column(source: &str, offset: usize) -> usize {
    let before = source.get(..offset).unwrap_or(source);
    before.rfind('\n').map_or(offset, |newline| offset - newline - 1)
}
