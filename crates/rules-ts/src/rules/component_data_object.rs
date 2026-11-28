use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR, OBJECT_EXPR};

use super::{info, vue};

/// Each instance of a component needs its own state, which Vue gets by calling `data`.
/// An object given directly is shared by every instance, so changing it in one changes it
/// in all; Vue 3 rejects it. Only the root instance of `new Vue` may use an object.
///
/// Reported are `data` options that are object literals, except in `new Vue` and
/// `createApp`.
pub(crate) struct ComponentDataObject(RuleInfo);

impl ComponentDataObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "component-data-object",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a Vue component's `data` is an object instead of a function, so all its instances share one state",
        ))
    }
}

impl Default for ComponentDataObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComponentDataObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let root = options.parent().and_then(tx0_syntax::SyntaxNode::parent).is_some_and(|c| {
                (c.kind() == NEW_EXPR || c.kind() == CALL_EXPR)
                    && crate::syntax::callee(c)
                        .is_some_and(|t| matches!(t.text(), b"Vue" | b"createApp" | b"createSSRApp"))
            });
            if root {
                continue;
            }
            let Some(data) = vue::member(options, "data") else { continue };
            if vue::value(data).is_some_and(|v| v.kind() == OBJECT_EXPR) {
                cx.report(data, "this `data` object is shared by every instance of the component").emit();
            }
        }
    }
}
