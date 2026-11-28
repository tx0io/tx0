use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{NAME, OBJECT_EXPR, PARAM};

use super::info;
use crate::syntax::unparen;

/// `function f(options = { retries: 3, timeout: 10 })` uses the defaults only when no
/// object is passed at all. A caller passing `{ retries: 5 }` loses the default timeout.
/// Destructuring with defaults per property, `{ retries = 3, timeout = 10 } = {}`, keeps
/// each default.
///
/// Reported are parameters whose default value is an object literal with at least one
/// property.
pub(crate) struct WholeObjectFallbackArgument(RuleInfo);

impl WholeObjectFallbackArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "whole-object-fallback-argument",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a parameter defaults to an object literal with properties, which a caller's partial object replaces whole",
        ))
    }
}

impl Default for WholeObjectFallbackArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WholeObjectFallbackArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for param in cx.nodes_of(PARAM) {
            if param.child(NAME).is_none() {
                continue;
            }
            let Some(value) = param.children().last().map(unparen).filter(|v| v.kind() == OBJECT_EXPR) else {
                continue;
            };
            if value.children().next().is_some() {
                cx.report(value, "a partial object passed by a caller replaces all of these defaults").emit();
            }
        }
    }
}
