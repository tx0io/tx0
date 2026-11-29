use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{COLON_EQ, DECLARE_SECTION, DEFAULT_KW, NOT_KW, VAR_DECL};

use super::info;
use crate::syntax::dialect;

/// A PL/SQL variable declared `NOT NULL` or `CONSTANT` without an initial value is
/// rejected by Oracle, since it would start as NULL.
pub(crate) struct NotNullVariableWithoutValue(RuleInfo);

impl NotNullVariableWithoutValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-null-variable-without-value",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a PL/SQL `NOT NULL` variable or constant is declared without an initial value",
        ))
    }
}

impl Default for NotNullVariableWithoutValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotNullVariableWithoutValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::PlSql {
            return;
        }
        for decl in cx.nodes_of(VAR_DECL) {
            if decl.parent().is_none_or(|p| p.kind() != DECLARE_SECTION) {
                continue;
            }
            let constant =
                decl.child_tokens().nth(1).is_some_and(|t| t.text().eq_ignore_ascii_case(b"constant"));
            let not_null = decl.child_token(NOT_KW).is_some();
            let initialized = decl.child_token(COLON_EQ).is_some() || decl.child_token(DEFAULT_KW).is_some();
            if (constant || not_null) && !initialized {
                let what = if constant { "a constant" } else { "a `NOT NULL` variable" };
                super::report(cx, decl, format!("{what} needs an initial value")).emit();
            }
        }
    }
}
