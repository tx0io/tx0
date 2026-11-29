use tx0_c::kind::{COMPOUND_STMT, EMPTY_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `a = 1; b = 2;` on one line: a reader scanning the left edge sees one statement, and
/// a debugger cannot stop on the second.
pub(crate) struct StatementsOnOneLine(RuleInfo);

impl StatementsOnOneLine {
    pub(crate) fn new() -> Self {
        Self(info(
            "statements-on-one-line",
            Tier::All,
            Level::Warning,
            &["style"],
            "two statements start on the same line",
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
        for block in cx.nodes_of(COMPOUND_STMT) {
            let mut previous: Option<tx0_syntax::SyntaxNode<'_>> = None;
            for child in block.children() {
                if crate::syntax::is_directive(child.kind()) || child.kind() == EMPTY_STMT {
                    previous = None;
                    continue;
                }
                if let Some(before) = previous {
                    let between = text
                        .get(before.text_range().end as usize..child.text_range().start as usize)
                        .unwrap_or_default();
                    if !between.contains(&b'\n') && !crate::syntax::recovered(child) {
                        found.push(child);
                    }
                }
                previous = Some(child);
            }
        }
        for stmt in found {
            cx.report(stmt, "this statement starts on the line of the one before").emit();
        }
    }
}
