use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{DATA_TYPE, L_PAREN};

use super::info;
use crate::syntax::{dialect, normalize};

/// In SQL Server, `varchar` without a length is `varchar(1)` in a declaration or column and
/// `varchar(30)` in `CAST` and `CONVERT`: longer values are cut off without an error. The
/// same holds for `char`, `nvarchar`, `nchar`, `binary` and `varbinary`.
pub(crate) struct StringTypeWithoutLength(RuleInfo);

impl StringTypeWithoutLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "string-type-without-length",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a T-SQL string or binary type has no length, so values are cut to 1 or 30 characters",
        ))
    }
}

impl Default for StringTypeWithoutLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringTypeWithoutLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for data_type in cx.nodes_of(DATA_TYPE) {
            let tokens: Vec<_> = data_type.child_tokens().collect();
            let [first] = tokens.as_slice() else { continue };
            let name = normalize(first.text());
            if !matches!(name.as_str(), "varchar" | "nvarchar" | "char" | "nchar" | "varbinary" | "binary") {
                continue;
            }
            if data_type.child_token(L_PAREN).is_some() {
                continue;
            }
            super::report(
                cx,
                data_type,
                format!("`{name}` without a length holds 1 character, or 30 in a cast"),
            )
            .emit();
        }
    }
}
