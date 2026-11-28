use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{BLOCK, IF_STMT, SEMICOLON, SOURCE_FILE, STMT_LIST, TRY_STMT, WHILE_STMT};

use super::info;
use crate::syntax::dialect;

/// T-SQL accepts most statements without `;`, but Microsoft has deprecated that, and newer
/// statements such as `MERGE`, `THROW` and common table expressions already need it.
/// Ending every statement with `;` keeps the code ready for that.
pub(crate) struct StatementWithoutTerminator(RuleInfo);

impl StatementWithoutTerminator {
    pub(crate) fn new() -> Self {
        Self(info(
            "statement-without-terminator",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a T-SQL statement does not end with `;`",
        ))
    }
}

impl Default for StatementWithoutTerminator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StatementWithoutTerminator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        let mut count = 0;
        let mut first = None;
        for list in cx.nodes_of(STMT_LIST).chain(cx.nodes_of(SOURCE_FILE)) {
            for statement in list.children() {
                let kind = statement.kind();
                if [BLOCK, IF_STMT, WHILE_STMT, TRY_STMT, tx0_sql::kind::LABEL, tx0_syntax::SyntaxKind::ERROR]
                    .contains(&kind)
                    || list.kind() == STMT_LIST
                        && list.parent().is_some_and(|p| {
                            p.kind() == IF_STMT
                                || p.kind() == tx0_sql::kind::ELSE_CLAUSE
                                || p.kind() == WHILE_STMT
                        })
                {
                    continue;
                }
                let terminated = statement
                    .last_token()
                    .and_then(tx0_syntax::SyntaxToken::next_token)
                    .is_some_and(|t| t.kind() == SEMICOLON);
                if !terminated {
                    count += 1;
                    first.get_or_insert(statement);
                }
            }
        }
        if let Some(statement) = first {
            super::report(cx, statement, format!("{count} statements do not end with `;`, the first here"))
                .emit();
        }
    }
}
