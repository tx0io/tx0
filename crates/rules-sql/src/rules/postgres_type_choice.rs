use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{COLUMN_DEF, DATA_TYPE};

use super::info;
use crate::syntax::{dialect, normalize};

/// Column types the PostgreSQL documentation and community advise against: `money`, whose
/// values depend on a locale setting; `char(n)`, which pads with blanks; `timestamp`
/// without time zone, which stores no zone and is read in whatever zone a client assumes;
/// and `serial`, whose sequence is not tied to the column as an identity column is.
pub(crate) struct PostgresTypeChoice(RuleInfo);

impl PostgresTypeChoice {
    pub(crate) fn new() -> Self {
        Self(info(
            "postgres-type-choice",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a PostgreSQL column uses `money`, `char(n)`, `timestamp` without time zone or `serial`",
        ))
    }
}

impl Default for PostgresTypeChoice {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PostgresTypeChoice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::Postgres {
            return;
        }
        for data_type in cx.nodes_of(DATA_TYPE) {
            if data_type.parent().is_none_or(|p| p.kind() != COLUMN_DEF) {
                continue;
            }
            let words: Vec<String> = data_type.child_tokens().map(|t| normalize(t.text())).collect();
            let Some(first) = words.first() else { continue };
            let advice = match first.as_str() {
                "money" => "`money` depends on the locale; use `numeric`",
                "char" | "character" if !words.iter().any(|w| w == "varying") => {
                    "`char(n)` pads with blanks; use `text` or `varchar`"
                }
                "timestamp" if !words.iter().any(|w| w == "with") => {
                    "`timestamp` stores no time zone; use `timestamptz`"
                }
                "serial" | "bigserial" | "smallserial" => "use an identity column instead of `serial`",
                _ => continue,
            };
            super::report(cx, data_type, advice).emit();
        }
    }
}
