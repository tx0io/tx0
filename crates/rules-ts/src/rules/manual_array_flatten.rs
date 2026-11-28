use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ARRAY_EXPR, CALL_EXPR, SPREAD_ELEMENT};

use super::info;
use crate::syntax::{arguments, callee, member, unparen};

/// `[].concat(...lists)` and `[].concat.apply([], lists)` flatten one level by hand.
/// `lists.flat()` says so, and does not hit the argument limit that spreading a large
/// array into a call does.
///
/// Reported are `concat` calls on an empty array literal with a single spread argument,
/// and `apply` on `[].concat` or `Array.prototype.concat`.
pub(crate) struct ManualArrayFlatten(RuleInfo);

impl ManualArrayFlatten {
    pub(crate) fn new() -> Self {
        Self(info(
            "manual-array-flatten",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an array of arrays is flattened with `concat` and spread or `apply`, where `flat()` does it",
        ))
    }
}

impl Default for ManualArrayFlatten {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManualArrayFlatten {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("concat") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((object, method)) = callee(call).and_then(member) else { continue };
            let object = unparen(object);
            let empty =
                |n: tx0_syntax::SyntaxNode<'_>| n.kind() == ARRAY_EXPR && n.children().next().is_none();
            let args = arguments(call);
            let flattened = match method {
                "concat" => empty(object) && matches!(args.as_slice(), [a] if a.kind() == SPREAD_ELEMENT),
                "apply" => member(object).is_some_and(|(inner, name)| {
                    name == "concat" && (empty(unparen(inner)) || inner.text() == b"Array.prototype")
                }),
                _ => false,
            };
            if flattened {
                cx.report(call, "this flattens an array by hand; `flat()` does it").emit();
            }
        }
    }
}
