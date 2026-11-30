use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::LITERAL;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{string_value, text_has};

/// A connection string with an empty password logs in to a database account that has no
/// password, which anyone who can reach the server can use as well. Such accounts belong to
/// development setups; in shared code the password comes from configuration or a secret
/// store, or the connection uses integrated authentication.
///
/// Reported are string literals that read as a connection string, with a server, host or
/// data source key, whose `Password` or `Pwd` key is empty. Strings that switch on
/// integrated security or trusted connections, which ignore the password, are left alone,
/// and so are files of tests.
pub(crate) struct EmptyDatabasePassword(RuleInfo);

impl EmptyDatabasePassword {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-database-password",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-521"],
            "a database connection string in the code has an empty password",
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

    fn check(&self, cx: &mut Context<'_>) {
        if cx.in_test_file() || !text_has(cx, &["assword=", "wd=", "assword =", "wd ="]) {
            return;
        }
        for literal in cx.nodes_of(LITERAL) {
            let Some(value) = string_value(literal) else { continue };
            if empty_password(&value) {
                cx.report(literal, "this connection string logs in with an empty password")
                    .note("take the password from configuration or a secret store, or use integrated authentication")
                    .emit();
            }
        }
    }
}

/// Whether a connection string names a server and has an empty password, and does not use
/// integrated authentication.
fn empty_password(text: &str) -> bool {
    let mut server = false;
    let mut empty = false;
    for part in text.split(';') {
        let Some((key, value)) = part.split_once('=') else { continue };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        match key.as_str() {
            "server" | "host" | "data source" | "datasource" | "address" | "addr" | "network address" => {
                server |= !value.is_empty();
            }
            "password" | "pwd" => empty |= value.is_empty() || value == "''" || value == "\"\"",
            "integrated security" | "trusted_connection" | "trusted connection"
                if !matches!(value.to_ascii_lowercase().as_str(), "false" | "no") =>
            {
                return false;
            }
            _ => {}
        }
    }
    server && empty
}
