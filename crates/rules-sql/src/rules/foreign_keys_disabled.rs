use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{GENERIC_STMT, SET_STMT};
use tx0_syntax::SyntaxNode;

use super::info;

/// `SET FOREIGN_KEY_CHECKS = 0` (MySQL) or `PRAGMA foreign_keys = OFF` (SQLite) turns off
/// referential checks, so rows that break foreign keys can be written and stay broken
/// after the checks are turned on again.
pub(crate) struct ForeignKeysDisabled(RuleInfo);

impl ForeignKeysDisabled {
    pub(crate) fn new() -> Self {
        Self(info(
            "foreign-keys-disabled",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "foreign key checks are turned off",
        ))
    }
}

impl Default for ForeignKeysDisabled {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForeignKeysDisabled {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let statements: Vec<SyntaxNode<'_>> =
            cx.nodes_of(SET_STMT).chain(cx.nodes_of(GENERIC_STMT)).collect();
        for statement in statements {
            let text = cx.text_of(statement).to_ascii_lowercase().replace(' ', "");
            let off = text.contains("foreign_key_checks=0")
                || text.starts_with("pragmaforeign_keys=off")
                || text.starts_with("pragmaforeign_keys=0");
            if off {
                super::report(
                    cx,
                    statement,
                    "rows that break foreign keys can be written while the checks are off",
                )
                .emit();
            }
        }
    }
}
