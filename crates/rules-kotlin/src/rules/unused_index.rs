use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.forEachIndexed { _, item -> }` asks for an index and ignores it; `forEach` says the
/// same.
pub(crate) struct UnusedIndex(RuleInfo);

impl UnusedIndex {
    pub(crate) fn new() -> Self {
        Self(info(
            "indexed-loop-ignores-index",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`forEachIndexed` or `mapIndexed` names the index `_`, which the plain function does without",
        ))
    }
}

impl Default for UnusedIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedIndex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let plain = match call.name() {
                Some("forEachIndexed") => "forEach",
                Some("mapIndexed") => "map",
                Some("filterIndexed") => "filter",
                Some("mapIndexedNotNull") => "mapNotNull",
                _ => continue,
            };
            let [lambda] = call.lambdas()[..] else { continue };
            let Some(params) = lambda.child(LAMBDA_PARAMS) else { continue };
            let first = params.children().find(|c| c.kind() == PARAM);
            if first.and_then(name_of) != Some("_") {
                continue;
            }
            cx.report(call.callee, format!("the index is ignored; `{plain}` does the same")).emit();
        }
    }
}
