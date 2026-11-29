use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::IF_STMT;

use super::info;

/// `} if (b) {` on one line looks like an `else if`, but the second `if` is a separate
/// statement that runs whatever the first one decided. Either `else` is missing or the
/// `if` belongs on its own line.
///
/// Reported are `if` statements that start on the same line as the closing brace of the
/// statement before them.
pub(crate) struct IfAfterClosingBrace(RuleInfo);

impl IfAfterClosingBrace {
    pub(crate) fn new() -> Self {
        Self(info(
            "if-after-closing-brace",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `if` starts on the line where the previous block closes, which reads like a forgotten `else`",
        ))
    }
}

impl Default for IfAfterClosingBrace {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IfAfterClosingBrace {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.parent().is_some_and(|p| p.kind() == IF_STMT) {
                continue;
            }
            let Some(previous) = crate::syntax::previous_sibling(stmt) else { continue };
            if previous.last_token().is_none_or(|t| t.text() != b"}") {
                continue;
            }
            let between = text
                .get(previous.text_range().end as usize..stmt.text_range().start as usize)
                .unwrap_or_default();
            if !between.contains('\n') {
                let Some(keyword) = stmt.first_token() else { continue };
                cx.report_span(
                    crate::syntax::token_span(keyword),
                    crate::symbol(stmt),
                    "this `if` starts on the line where the previous block ends; an `else` may be missing",
                )
                .emit();
            }
        }
    }
}
