use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{OPERATOR, WHERE_CLAUSE};

use super::info;
use crate::syntax::dialect;

/// `WHERE a.id *= b.id` is the outer join syntax of old SQL Server versions, which current
/// versions reject. `LEFT JOIN ... ON` says the same.
pub(crate) struct LegacyOuterJoin(RuleInfo);

impl LegacyOuterJoin {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-outer-join",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an outer join is written with `*=` or `=*`, which SQL Server no longer accepts",
        ))
    }
}

impl Default for LegacyOuterJoin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyOuterJoin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::TSql {
            return;
        }
        for clause in cx.nodes_of(WHERE_CLAUSE) {
            for token in clause.tokens() {
                if token.kind() == OPERATOR && token.text() == b"*=" {
                    super::report_token(
                        cx,
                        token,
                        "`*=` is an outer join syntax SQL Server no longer accepts; use `LEFT JOIN`",
                    )
                    .emit();
                }
            }
        }
    }
}
