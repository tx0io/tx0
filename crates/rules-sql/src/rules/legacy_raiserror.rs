use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{GENERIC_STMT, INT};

use super::info;

/// `RAISERROR 50001 'message'`, without parentheses, is a syntax that SQL Server 2012
/// removed; the batch no longer compiles. `RAISERROR('message', 16, 1)` or `THROW` works.
pub(crate) struct LegacyRaiserror(RuleInfo);

impl LegacyRaiserror {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-raiserror",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`RAISERROR` is written in the old form without parentheses, which SQL Server removed",
        ))
    }
}

impl Default for LegacyRaiserror {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyRaiserror {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(GENERIC_STMT) {
            let mut tokens = statement.child_tokens();
            if tokens.next().is_some_and(|t| t.text().eq_ignore_ascii_case(b"raiserror"))
                && tokens.next().is_some_and(|t| t.kind() == INT)
            {
                super::report(
                    cx,
                    statement,
                    "this form of `RAISERROR` no longer compiles; use `RAISERROR(...)` or `THROW`",
                )
                .emit();
            }
        }
    }
}
