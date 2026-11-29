use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{MERGE_STMT, SEMICOLON};

use super::info;
use crate::syntax::dialect;

/// SQL Server requires a `MERGE` statement to end with `;` and rejects it otherwise, unlike
/// most statements, where the semicolon may be left out. Only files in the T-SQL dialect
/// are checked.
pub(crate) struct MergeWithoutTerminator(RuleInfo);

impl MergeWithoutTerminator {
    pub(crate) fn new() -> Self {
        Self(info(
            "merge-without-terminator",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a T-SQL `MERGE` statement does not end with `;`",
        ))
    }
}

impl Default for MergeWithoutTerminator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MergeWithoutTerminator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for merge in cx.nodes_of(MERGE_STMT) {
            let terminated = merge
                .last_token()
                .and_then(tx0_syntax::SyntaxToken::next_token)
                .is_some_and(|t| t.kind() == SEMICOLON);
            if !terminated && !crate::syntax::has_error(merge) {
                super::report(cx, merge, "SQL Server requires `MERGE` to end with `;`").emit();
            }
        }
    }
}
