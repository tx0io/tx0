use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{
    BLOCK, ELIF_CLAUSE, ELSE_CLAUSE, FOR_STMT, IF_STMT, PASS_STMT, WHILE_STMT, WITH_STMT,
};
use tx0_rule::{Context, Rule};

use super::info;

/// A block that does nothing is either unfinished or there for a reason that deserves a
/// comment, on the line of the `pass` or right above it. Empty `except` blocks are covered by their own check, and empty function and class
/// bodies are left to the rules about them.
pub(crate) struct EmptyBlock(RuleInfo);

impl EmptyBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-block",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "an `if`, loop or `with` block holds only `pass` and no comment saying why",
        ))
    }
}

impl Default for EmptyBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("pass") {
            return;
        }
        for stmt in cx.nodes_of(PASS_STMT) {
            let Some(block) = stmt.parent().filter(|b| b.kind() == BLOCK) else { continue };
            let Some(owner) = block.parent() else { continue };
            if ![IF_STMT, ELIF_CLAUSE, ELSE_CLAUSE, FOR_STMT, WHILE_STMT, WITH_STMT].contains(&owner.kind()) {
                continue;
            }
            if owner.kind() == ELSE_CLAUSE
                && owner.parent().is_some_and(|p| p.kind() == tx0_python::kind::TRY_STMT)
            {
                continue;
            }
            if block.children().count() != 1 {
                continue;
            }
            if explained(cx.text(), stmt.text_range().start as usize) {
                continue;
            }
            let Some(keyword) = owner.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(owner),
                "this block does nothing and says not why",
            )
            .emit();
        }
    }
}

/// Whether a comment explains the statement at `offset`: one on its own line, or on lines
/// right above it that hold only comments.
fn explained(text: &str, offset: usize) -> bool {
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[offset..].find('\n').map_or(text.len(), |i| offset + i);
    if text[offset..line_end].contains('#') {
        return true;
    }
    text[..line_start]
        .lines()
        .rev()
        .take_while(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
        .any(|l| l.trim_start().starts_with('#'))
}
