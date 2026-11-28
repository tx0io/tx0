use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, string_value};
use crate::scope::Scopes;
use crate::types::names_class;

/// `DriverManager.getConnection(url, "admin", "")` connects with an empty password,
/// which means the database accepts anyone who can reach it with that user name
/// (CWE-521).
///
/// Reported is `DriverManager.getConnection` with an empty string literal as the password.
pub(crate) struct EmptyDatabasePassword(RuleInfo);

impl EmptyDatabasePassword {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-database-password",
            Tier::Default,
            Level::Error,
            &["security", "cwe-521"],
            "a database connection is opened with an empty password",
        ))
    }
}

impl Default for EmptyDatabasePassword {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyDatabasePassword {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["getConnection"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (_, call) in calls_named(cx, &["getConnection"]) {
            let args: Vec<_> = call.arguments().collect();
            if args.len() == 3
                && call.receiver.is_some_and(|r| names_class(&scopes, r, "java.sql.DriverManager"))
                && string_value(args[2]).is_some_and(|p| p.is_empty())
            {
                found.push((args[2], "the database is opened with an empty password"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
