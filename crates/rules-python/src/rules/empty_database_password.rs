use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::STRING_LIT;
use tx0_rule::{Context, Rule};

use crate::api::{Args, calls_named};
use crate::syntax::{string_value, unparen};

use super::info;

/// An empty password means the database accepts connections without one for that user, so
/// anyone who can reach it can log in. Checked are `password=""` and `passwd=""` given to the
/// common drivers, and connection URLs of `SQLAlchemy` with a user and an empty password.
pub(crate) struct EmptyDatabasePassword(RuleInfo);

impl EmptyDatabasePassword {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-database-password",
            Tier::Recommended,
            Level::Warning,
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

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("connect") && !cx.text().contains("create_engine") {
            return;
        }
        let names = [
            "psycopg2.connect",
            "psycopg.connect",
            "pymysql.connect",
            "MySQLdb.connect",
            "mysql.connector.connect",
            "asyncpg.connect",
            "sqlalchemy.create_engine",
        ];
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, &names) {
            let Some(args) = Args::of(call) else { continue };
            let empty = ["password", "passwd"].iter().filter_map(|k| args.keyword(k)).find(|v| {
                let v = unparen(*v);
                v.kind() == STRING_LIT && string_value(v).is_some_and(|s| s.value.is_empty())
            });
            if let Some(value) = empty {
                cx.report(value, "the database password is empty").emit();
                continue;
            }
            if name == "sqlalchemy.create_engine"
                && let Some(url) = args.positional.first().and_then(|u| string_value(unparen(*u)))
                && empty_url_password(&url.value)
            {
                cx.report(call, "the connection URL gives a user with an empty password").emit();
            }
        }
    }
}

/// Whether a URL such as `postgresql://user:@host/db` gives a user and an empty password.
fn empty_url_password(url: &[u8]) -> bool {
    let Some(at) = url.windows(3).position(|w| w == b"://") else { return false };
    let rest = &url[at + 3..];
    let Some(end) = rest.iter().position(|b| *b == b'@') else { return false };
    let user_info = &rest[..end];
    user_info.ends_with(b":") && user_info.len() > 1
}
