use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule, Triggers};

use super::facts::int_value;
use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, recovered};
use crate::types::is_class;

/// The parameters of a JDBC statement and the columns of a result set are numbered from 1,
/// as the `java.sql` documentation says. `statement.setString(0, name)` and
/// `rows.getInt(0)` throw an `SQLException` for the invalid index.
///
/// Reported is a `set...` call on a `PreparedStatement` or `CallableStatement`, and a
/// `get...` or `update...` call on a `ResultSet` or a column method of
/// `ResultSetMetaData`, whose first argument is an integer literal of 0 or less, on a
/// variable declared with one of these types.
pub(crate) struct JdbcIndexZero(RuleInfo);

impl JdbcIndexZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "jdbc-index-zero",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a JDBC parameter or column is addressed with index 0 or less, but they are numbered from 1",
        ))
    }
}

impl Default for JdbcIndexZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JdbcIndexZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            let name = call.name.text();
            let Some(receiver) = call.receiver else { continue };
            let Some(index) = call.arguments().next().and_then(int_value) else { continue };
            if index > 0 {
                continue;
            }
            let statement = name.starts_with(b"set")
                && call.arg_count() >= 2
                && (is_class(&scopes, receiver, "java.sql.PreparedStatement")
                    || is_class(&scopes, receiver, "java.sql.CallableStatement"));
            let row = (name.starts_with(b"get") || name.starts_with(b"update"))
                && is_class(&scopes, receiver, "java.sql.ResultSet");
            let meta = (name.starts_with(b"getColumn") || name.starts_with(b"is"))
                && call.arg_count() == 1
                && is_class(&scopes, receiver, "java.sql.ResultSetMetaData");
            if (statement || row || meta) && !recovered(expr) {
                found.push((expr, index));
            }
        }
        for (expr, index) in found {
            cx.report(expr, format!("JDBC indexes start at 1, so index {index} throws an `SQLException`"))
                .emit();
        }
    }
}
