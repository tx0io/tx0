use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{
    AS_KW, BEGIN_KW, ELSE_KW, GO_SEP, SEMICOLON, SOURCE_FILE, STMT_LIST, THROW_KW, THROW_STMT, WITH_CLAUSE,
    WITH_KW,
};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::dialect;

/// In SQL Server a statement that starts with `WITH` (a common table expression) or a
/// `THROW` must follow a `;`: without it, the previous statement swallows the keyword and
/// the batch fails to compile. A `;` at the end of the previous statement, or before the
/// `WITH`, fixes it.
pub(crate) struct UnterminatedBeforeWith(RuleInfo);

impl UnterminatedBeforeWith {
    pub(crate) fn new() -> Self {
        Self(info(
            "unterminated-before-with",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a T-SQL statement starting with `WITH` or `THROW` follows a statement not ended by `;`",
        ))
    }
}

impl Default for UnterminatedBeforeWith {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnterminatedBeforeWith {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql || !cx.tree().errors().is_empty() {
            return;
        }
        let starts: Vec<SyntaxNode<'_>> = cx
            .nodes_of(WITH_CLAUSE)
            .filter_map(tx0_syntax::SyntaxNode::parent)
            .chain(cx.nodes_of(THROW_STMT))
            .collect();
        for statement in starts {
            let Some(first) = statement.first_token() else { continue };
            if first.kind() != WITH_KW && first.kind() != THROW_KW {
                continue;
            }
            if statement.parent().is_none_or(|p| p.kind() != SOURCE_FILE && p.kind() != STMT_LIST) {
                continue;
            }
            let Some(previous) = first.prev_token() else { continue };
            if matches!(previous.kind(), k if k == SEMICOLON || k == GO_SEP || k == BEGIN_KW || k == AS_KW || k == ELSE_KW)
            {
                continue;
            }
            // The first statement of a list follows its opener, such as `BEGIN TRY`.
            if statement.parent().is_some_and(|p| p.first_child() == Some(statement))
                && statement.parent().is_some_and(|p| p.kind() == STMT_LIST)
            {
                continue;
            }
            let keyword = String::from_utf8_lossy(first.text()).to_uppercase();
            super::report(cx, statement, format!("the statement before `{keyword}` must end with `;`"))
                .emit();
        }
    }
}
