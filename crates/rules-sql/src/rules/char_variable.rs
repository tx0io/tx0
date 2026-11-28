use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{DATA_TYPE, PARAM, VAR_DECL};

use super::info;
use crate::syntax::{dialect, normalize};

/// A PL/SQL variable of type `CHAR` pads its value with blanks to the declared length, so
/// comparisons with `VARCHAR2` values fail unexpectedly. `VARCHAR`, for its part, may
/// change meaning in future Oracle versions. `VARCHAR2` is the string type to use.
pub(crate) struct CharVariable(RuleInfo);

impl CharVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "char-variable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a PL/SQL variable or parameter is declared as `CHAR` or `VARCHAR` instead of `VARCHAR2`",
        ))
    }
}

impl Default for CharVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CharVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::PlSql {
            return;
        }
        for data_type in cx.nodes_of(DATA_TYPE) {
            if !data_type.parent().is_some_and(|p| p.kind() == VAR_DECL || p.kind() == PARAM) {
                continue;
            }
            let Some(first) = data_type.first_token() else { continue };
            let name = normalize(first.text());
            if matches!(name.as_str(), "char" | "character" | "varchar")
                && data_type.child_tokens().count() <= 4
            {
                super::report(cx, data_type, format!("use `VARCHAR2` rather than `{}`", name.to_uppercase()))
                    .emit();
            }
        }
    }
}
