use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::CALL_EXPR;

use super::info;
use crate::syntax::{arguments, callee_name};

/// `append`, `prepend`, `before`, `after` and `replaceWith` take several nodes and strings at
/// once and are called on the node they relate to, so `parent.insertBefore(node, ref)`
/// becomes `ref.before(node)`.
///
/// Reported are calls of `appendChild`, `insertBefore` and `replaceChild` with the number of
/// arguments the DOM methods take.
pub(crate) struct LegacyDomInsertion(RuleInfo);

impl LegacyDomInsertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-dom-insertion",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a node is inserted with `appendChild`, `insertBefore` or `replaceChild` where the newer DOM methods are simpler",
        ))
    }
}

impl Default for LegacyDomInsertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LegacyDomInsertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !text.contains("appendChild") && !text.contains("insertBefore") && !text.contains("replaceChild") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = callee_name(call) else { continue };
            let (count, replacement) = match name {
                "appendChild" => (1, "`append`"),
                "insertBefore" => (2, "`before` on the reference node"),
                "replaceChild" => (2, "`replaceWith` on the old node"),
                _ => continue,
            };
            if arguments(call).len() == count && call.child_token(tx0_ts::kind::QUESTION_DOT).is_none() {
                cx.report(call, format!("`{name}` is the older form of {replacement}")).emit();
            }
        }
    }
}
