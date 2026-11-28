use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ALTER_KW, DATABASE_KW, GENERIC_STMT};

use super::info;

/// `ALTER DATABASE ... SET TRUSTWORTHY ON` lets code in the database act with rights on
/// the whole server, so anyone who owns the database or can create code in it can take
/// over the server. Module signing grants what code needs instead.
pub(crate) struct TrustworthyDatabase(RuleInfo);

impl TrustworthyDatabase {
    pub(crate) fn new() -> Self {
        Self(info(
            "trustworthy-database",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-250"],
            "a SQL Server database is marked `TRUSTWORTHY`, which lets its code act on the whole server",
        ))
    }
}

impl Default for TrustworthyDatabase {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TrustworthyDatabase {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(GENERIC_STMT) {
            let tokens: Vec<_> = statement.child_tokens().collect();
            if tokens.first().is_none_or(|t| t.kind() != ALTER_KW)
                || tokens.get(1).is_none_or(|t| t.kind() != DATABASE_KW)
            {
                continue;
            }
            let on = tokens.windows(2).any(|w| {
                w[0].text().eq_ignore_ascii_case(b"trustworthy") && w[1].text().eq_ignore_ascii_case(b"on")
            });
            if on {
                super::report(
                    cx,
                    statement,
                    "a trustworthy database lets its code act with server-wide rights",
                )
                .emit();
            }
        }
    }
}
