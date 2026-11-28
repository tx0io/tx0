use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::MEMBER_ACCESS;
use tx0_rule::{Context, Rule};

use crate::syntax::{Call, calls_named, unparen};

use super::info;

/// `query.ToList().Count` builds a list of every element and throws it away after reading
/// one number; `query.Count()` counts without the copy, and `query.Any()` stops at the first
/// element. The rule reports `Count`, `Length`, `Count()` and `Any()` right after `ToList()`
/// or `ToArray()`.
pub(crate) struct MaterializedToCount(RuleInfo);

impl MaterializedToCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "materialized-to-count",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a sequence is copied into a list or array only to count it or to test it for elements",
        ))
    }
}

impl Default for MaterializedToCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MaterializedToCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["ToList()", "ToArray()"]) {
            return;
        }
        for access in cx.nodes_of(MEMBER_ACCESS) {
            let Some(member) = access.child_tokens().last() else { continue };
            if member.text() != b"Count" && member.text() != b"Length" {
                continue;
            }
            if access.parent().is_some_and(|p| p.kind() == tx0_csharp::kind::INVOCATION_EXPR) {
                continue;
            }
            let Some(inner) = access.first_child().map(unparen).and_then(Call::of) else { continue };
            if (inner.named("ToList") || inner.named("ToArray")) && inner.arg_count() == 0 {
                let name = String::from_utf8_lossy(inner.name.text()).into_owned();
                cx.report(access, format!("the sequence is copied by `{name}` only to be counted")).emit();
            }
        }
        for call in calls_named(cx, &["Count", "Any", "LongCount"]) {
            let Some(inner) = call.receiver.map(unparen).and_then(Call::of) else { continue };
            if (inner.named("ToList") || inner.named("ToArray")) && inner.arg_count() == 0 {
                let name = String::from_utf8_lossy(inner.name.text()).into_owned();
                cx.report(call.node, format!("the sequence is copied by `{name}` only to be counted")).emit();
            }
        }
    }
}
