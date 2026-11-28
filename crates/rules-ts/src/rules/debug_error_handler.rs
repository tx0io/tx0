use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, IF_STMT};

use super::info;
use crate::syntax::{arguments, callee_name, unparen};

/// The `errorhandler` middleware shows the error and its stack trace in the response. In
/// production that tells attackers about the code, its paths and its dependencies.
///
/// Reported are `app.use` calls given `errorhandler()` or `express.errorHandler()`, unless
/// an enclosing `if` tests the environment.
pub(crate) struct DebugErrorHandler(RuleInfo);

impl DebugErrorHandler {
    pub(crate) fn new() -> Self {
        Self(info(
            "debug-error-handler",
            Tier::Recommended,
            Level::Warning,
            &["security"],
            "an Express app installs the development error handler, which sends stack traces to clients",
        ))
    }
}

impl Default for DebugErrorHandler {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DebugErrorHandler {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("rrorhandler") && !cx.text().contains("errorHandler") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if callee_name(call) != Some("use") {
                continue;
            }
            let debug = arguments(call).iter().map(|a| unparen(*a)).any(|a| {
                a.kind() == CALL_EXPR
                    && crate::syntax::callee(a).is_some_and(|c| {
                        matches!(c.text(), b"errorhandler" | b"errorHandler" | b"express.errorHandler")
                    })
            });
            let guarded = call.ancestors().any(|a| {
                a.kind() == IF_STMT
                    && a.first_child()
                        .is_some_and(|c| c.text().windows(3).any(|w| w == b"env" || w == b"ENV"))
            });
            if debug && !guarded {
                cx.report(call, "this error handler sends stack traces to clients").emit();
            }
        }
    }
}
