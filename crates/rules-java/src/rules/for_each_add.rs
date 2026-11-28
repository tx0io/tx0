use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{METHOD_CALL, METHOD_REF};

use super::support::calls_named;
use crate::syntax::unparen;

/// `stream.forEach(results::add)` fills a collection from outside the stream, which breaks
/// as soon as the stream runs in parallel and hides that the stream produces a collection.
/// `collect` or `toList()` says it directly.
///
/// Reported is `forEach` or `forEachOrdered` on the result of another call, given a method
/// reference to `add`.
pub(crate) struct ForEachAdd(RuleInfo);

impl ForEachAdd {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-each-add",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a stream adds its elements to a collection with `forEach(list::add)`, where `collect` or `toList` builds the collection",
        ))
    }
}

impl Default for ForEachAdd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForEachAdd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["forEach", "forEachOrdered"]) {
            if call.receiver.is_none_or(|r| unparen(r).kind() != METHOD_CALL) || call.arg_count() != 1 {
                continue;
            }
            let Some(arg) = call.arguments().next().map(unparen).filter(|a| a.kind() == METHOD_REF) else {
                continue;
            };
            if arg.last_token().is_some_and(|t| t.text() == b"add") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this stream fills a collection from outside; `collect` or `toList` builds it")
                .emit();
        }
    }
}
