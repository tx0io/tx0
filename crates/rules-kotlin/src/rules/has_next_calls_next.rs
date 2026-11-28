use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `hasNext()` must not change the iterator: callers may call it any number of times before
/// `next()`. Calling `next()` inside it consumes an element each time, so elements are skipped.
pub(crate) struct HasNextCallsNext(RuleInfo);

impl HasNextCallsNext {
    pub(crate) fn new() -> Self {
        Self(info(
            "has-next-calls-next",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an iterator's `hasNext` calls `next`, which moves the iterator instead of only looking",
        ))
    }
}

impl Default for HasNextCallsNext {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HasNextCallsNext {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(FUN_DECL) {
            if name_of(decl) != Some("hasNext") || !has_modifier(decl, OVERRIDE_KW) {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let found = body.descendants().find(|n| {
                Call::of(*n).is_some_and(|c| {
                    c.name() == Some("next")
                        && c.arg_count() == 0
                        && c.receiver().is_none_or(|r| unparen(r).kind() == THIS_EXPR)
                })
            });
            let Some(found) = found else { continue };
            cx.report(found, "`hasNext` calls `next`, which consumes an element").emit();
        }
    }
}
