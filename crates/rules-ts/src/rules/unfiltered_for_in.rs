use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{BLOCK, FOR_IN_STMT, IF_STMT};

use super::info;

/// `for...in` also visits enumerable properties inherited through the prototype chain, such
/// as those added by libraries to `Object.prototype`. A loop that does not filter them
/// with `Object.hasOwn` acts on keys the object does not have itself. `Object.keys` gives
/// the own keys only.
///
/// Reported are `for...in` loops whose body does not start with an `if` statement.
pub(crate) struct UnfilteredForIn(RuleInfo);

impl UnfilteredForIn {
    pub(crate) fn new() -> Self {
        Self(info(
            "unfiltered-for-in",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `for...in` loop acts on every enumerable property, including inherited ones, without filtering",
        ))
    }
}

impl Default for UnfilteredForIn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnfilteredForIn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(FOR_IN_STMT) {
            let Some(body) = stmt.children().last() else { continue };
            let filtered = match body.kind() {
                k if k == IF_STMT => true,
                k if k == BLOCK => body.children().next().is_none_or(|s| s.kind() == IF_STMT),
                _ => false,
            };
            if !filtered {
                let Some(keyword) = stmt.first_token() else { continue };
                cx.report_span(
                    crate::syntax::token_span(keyword),
                    crate::symbol(stmt),
                    "this loop also visits inherited properties",
                )
                .emit();
            }
        }
    }
}
