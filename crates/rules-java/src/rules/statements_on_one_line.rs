use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{BLOCK, SWITCH_GROUP, SWITCH_LABEL};

use super::layout::same_line;

/// Two statements on one line are read as one, stepped over as one in a debugger, and
/// hide each other in a diff.
///
/// Reported is a statement of a block or a `case` group that starts on the line where the
/// statement before it ends. A `case` label does not count as a statement.
pub(crate) struct StatementsOnOneLine(RuleInfo);

impl StatementsOnOneLine {
    pub(crate) fn new() -> Self {
        Self(info(
            "shared-statement-line",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a statement starts on the line where the previous statement ends",
        ))
    }
}

impl Default for StatementsOnOneLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StatementsOnOneLine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text().as_bytes();
        let mut found = Vec::new();
        for kind in [BLOCK, SWITCH_GROUP] {
            for list in cx.nodes_of(kind) {
                let mut previous: Option<u32> = None;
                for child in list.children() {
                    if child.kind() == SWITCH_LABEL || child.kind() == tx0_syntax::SyntaxKind::ERROR {
                        previous = None;
                        continue;
                    }
                    let range = child.text_range();
                    if previous.is_some_and(|end| same_line(text, end, range.start)) {
                        found.push(child);
                    }
                    previous = Some(range.end);
                }
            }
        }
        found.sort_by_key(|n| n.id());
        for stmt in found {
            cx.report(stmt, "this statement shares a line with the one before it").emit();
        }
    }
}
