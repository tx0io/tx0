use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// In annotation arguments, `[a, b]` is the array literal; `arrayOf(a, b)` says the same with
/// more noise.
pub(crate) struct ArrayInAnnotation(RuleInfo);

impl ArrayInAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-call-in-annotation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an annotation argument uses `arrayOf(...)` where the literal `[...]` is allowed",
        ))
    }
}

impl Default for ArrayInAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayInAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for annotation in cx.nodes_of(ANNOTATION) {
            for node in annotation.descendants() {
                let Some(call) = Call::of(node) else { continue };
                if call.name() != Some("arrayOf")
                    || call.callee.kind() != NAME_REF
                    || !call.lambdas().is_empty()
                {
                    continue;
                }
                let Some(list) = node.child(ARG_LIST) else { continue };
                let inner = text(list);
                let replacement = format!("[{}]", &inner[1..inner.len() - 1]);
                cx.report(node, "`[...]` is the array literal of annotations")
                    .fix(Applicability::Safe, "use `[...]`", vec![tx0_rule::replace(node, replacement)])
                    .emit();
            }
        }
    }
}
