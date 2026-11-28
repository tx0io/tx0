use std::collections::BTreeMap;

use tx0_config::{Level, RuleInfo, Tier};
use tx0_ir::Span;
use tx0_rule::{Context, Rule};

use super::flow::{Flow, condition_at, node_at};
use super::implied::decided;
use super::info;

/// ```java
/// if (count > limit) {
///     ...
///     if (count > limit) { // always true: nothing between changed either
/// ```
///
/// A test that an earlier test on every path to it has already settled is either dead
/// weight or a sign that the wrong variable or operator is used; when it is always false,
/// the code it guards never runs.
///
/// The rule tracks, through the shared IR, which comparisons are known to hold on every
/// path to a point: `a < b`, `a == b`, `x instanceof T` and boolean variables, learned
/// from the branches taken. A local variable is a new value at every assignment, so an
/// assignment in between ends what is known about it, and fields and method results are
/// read afresh each time and never known. Reported is a condition whose comparison, or its
/// mirror image (`b > a` for `a < b`, `!=` for `==`), was already decided, and an equality
/// with a constant where the value is known to equal another constant. An `assert` decides
/// nothing, since repeating its test in an `if` for when assertions are off is common
/// practice. A `finally` block is reported only when every copy the lowering makes of it is
/// decided the same way.
pub(crate) struct ConditionAlreadyDecided(RuleInfo);

impl ConditionAlreadyDecided {
    pub(crate) fn new() -> Self {
        Self(info(
            "condition-already-decided",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a condition repeats a test that has already decided it on every path",
        ))
    }
}

impl Default for ConditionAlreadyDecided {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionAlreadyDecided {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let flow = Flow::of(cx);
        let tree = cx.tree();
        // For each condition: its value and the earlier test in every copy, if decided.
        let mut conditions: BTreeMap<Span, Option<(bool, Span)>> = BTreeMap::new();
        for (body, _) in flow.bodies() {
            let in_assert = |span: Span| {
                node_at(tree, span).is_some_and(|n| {
                    crate::syntax::enclosing(n).any(|a| a.kind() == tx0_java::kind::ASSERT_STMT)
                })
            };
            for (span, decision) in decided(body, &in_assert) {
                conditions
                    .entry(span)
                    .and_modify(|known| {
                        if known.map(|k| k.0) != decision.map(|d| d.0) {
                            *known = None;
                        }
                    })
                    .or_insert(decision);
            }
        }
        let mut found = Vec::new();
        for (span, decision) in conditions {
            let Some((truth, from)) = decision else { continue };
            let Some(node) = condition_at(tree, span) else { continue };
            let Some(earlier) = node_at(tree, from) else { continue };
            found.push((node, truth, earlier));
        }
        for (node, truth, earlier) in found {
            let text = crate::syntax::one_line(cx, node);
            cx.report(node, format!("`{text}` is always {truth} here, as an earlier test decided"))
                .label(earlier, "this test decides it")
                .note("nothing between the two tests changes what they compare")
                .emit();
        }
    }
}
