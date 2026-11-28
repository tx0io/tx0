use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ALIAS, SELECT_ITEM, STRING};

use super::info;

/// `SELECT total AS 'Total'` names a column with a string literal, which SQL Server has
/// deprecated and which reads as a value. A quoted identifier, `"Total"` or `[Total]`,
/// names the column.
pub(crate) struct StringLiteralAlias(RuleInfo);

impl StringLiteralAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-literal-alias",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a column alias is written as a string literal",
        ))
    }
}

impl Default for StringLiteralAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringLiteralAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for alias in cx.nodes_of(ALIAS) {
            if alias.parent().is_some_and(|p| p.kind() == SELECT_ITEM) && alias.child_token(STRING).is_some()
            {
                super::report(cx, alias, "a string literal as an alias; quote it as a name instead").emit();
            }
        }
    }
}
