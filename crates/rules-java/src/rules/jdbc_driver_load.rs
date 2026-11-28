use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::{calls_named, string_value};
use crate::scope::Scopes;
use crate::types::names_class;

/// Since JDBC 4, `DriverManager` finds drivers on the class path through the service
/// loader, as its documentation says. `Class.forName("org.postgresql.Driver")` is left over
/// from older versions; it ties the code to one driver class by name and fails when the
/// driver is replaced.
///
/// Reported is `Class.forName` with a string literal that names a class ending in
/// `Driver`.
pub(crate) struct JdbcDriverLoad(RuleInfo);

impl JdbcDriverLoad {
    pub(crate) fn new() -> Self {
        Self(info(
            "jdbc-driver-load",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a JDBC driver is loaded with Class.forName, which JDBC 4 does by itself",
        ))
    }
}

impl Default for JdbcDriverLoad {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for JdbcDriverLoad {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["forName"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["forName"]) {
            let Some(arg) = call.arguments().next() else { continue };
            let on_class = call.receiver.is_some_and(|r| names_class(&scopes, r, "java.lang.Class"));
            if on_class && string_value(arg).is_some_and(|n| n.ends_with("Driver") && n.contains('.')) {
                found.push((node, "JDBC 4 loads drivers by itself; this call is not needed"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
