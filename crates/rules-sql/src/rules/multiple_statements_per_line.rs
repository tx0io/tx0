use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{SOURCE_FILE, STMT_LIST};
use tx0_syntax::SyntaxNode;

use super::info;

/// Two statements on one line are easy to miss when reading, and a diff of the line
/// changes both.
pub(crate) struct MultipleStatementsPerLine(RuleInfo);

impl MultipleStatementsPerLine {
    pub(crate) fn new() -> Self {
        Self(info(
            "multiple-statements-per-line",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a line holds more than one statement",
        ))
    }
}

impl Default for MultipleStatementsPerLine {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MultipleStatementsPerLine {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let lists: Vec<SyntaxNode<'_>> = cx.nodes_of(SOURCE_FILE).chain(cx.nodes_of(STMT_LIST)).collect();
        let text = cx.text().as_bytes();
        for list in lists {
            let statements: Vec<SyntaxNode<'_>> = list
                .children()
                .filter(|c| c.kind() != tx0_syntax::SyntaxKind::ERROR && c.kind() != tx0_sql::kind::LABEL)
                .collect();
            for pair in statements.windows(2) {
                let end = pair[0].text_range().end as usize;
                let start = pair[1].text_range().start as usize;
                if start > end && !text[end..start].contains(&b'\n') {
                    super::report(cx, pair[1], "another statement starts on the same line").emit();
                }
            }
        }
    }
}
