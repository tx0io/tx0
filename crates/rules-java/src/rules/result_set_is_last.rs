use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::scope::Scopes;

/// To tell whether the current row is the last, a driver may have to fetch the next one,
/// and for some result set types the call is not supported at all. A loop on `next()`
/// knows when the rows end without asking.
///
/// Reported is `isLast()` on a variable declared as a `ResultSet`.
pub(crate) struct ResultSetIsLast(RuleInfo);

impl ResultSetIsLast {
    pub(crate) fn new() -> Self {
        Self(info(
            "result-set-lookahead",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "`isLast()` is called on a JDBC result set, which may have to read ahead a row to answer",
        ))
    }
}

impl Default for ResultSetIsLast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ResultSetIsLast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["isLast"]) {
            let declared = call
                .receiver
                .and_then(|r| scopes.variable_of(r))
                .and_then(|v| v.ty)
                .and_then(crate::decl::simple_name);
            if call.arg_count() == 0 && declared == Some(b"ResultSet") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "`isLast` may make the driver read ahead a row").emit();
        }
    }
}
