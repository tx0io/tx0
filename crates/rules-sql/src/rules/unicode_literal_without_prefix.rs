use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::STRING;
use tx0_syntax::TokenId;

use super::info;
use crate::syntax::dialect;

/// In SQL Server a string literal without the `N` prefix is converted to the database's
/// code page, so characters outside it, such as Cyrillic or Chinese letters in a Latin
/// database, become question marks before they reach an `nvarchar` column.
pub(crate) struct UnicodeLiteralWithoutPrefix(RuleInfo);

impl UnicodeLiteralWithoutPrefix {
    pub(crate) fn new() -> Self {
        Self(info(
            "unicode-literal-without-prefix",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a T-SQL string literal with characters outside ASCII has no `N` prefix",
        ))
    }
}

impl Default for UnicodeLiteralWithoutPrefix {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnicodeLiteralWithoutPrefix {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if dialect(tree.root()) != Dialect::TSql {
            return;
        }
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        for id in 0..count {
            let token = tree.token(TokenId(id));
            if token.kind() != STRING || !token.text().starts_with(b"'") {
                continue;
            }
            if token.text().iter().any(|b| *b >= 0x80) {
                super::report_token(
                    cx,
                    token,
                    "characters outside the code page are lost without the `N` prefix",
                )
                .emit();
            }
        }
    }
}
