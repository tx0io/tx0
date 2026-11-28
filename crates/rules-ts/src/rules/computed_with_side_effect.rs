use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ASSIGN_EXPR, CALL_EXPR, OBJECT_EXPR, THIS_EXPR};

use super::{info, vue};
use crate::syntax::{callee, member, operation, unparen};

/// Vue evaluates computed properties lazily, caches them and may evaluate them at any time
/// during rendering. One that assigns to `this.x` or mutates an array of the component
/// changes state in the middle of a render, which can loop or leave the view inconsistent.
///
/// Reported are assignments to `this.name` and calls of `push`, `pop`, `shift`, `unshift`,
/// `splice`, `sort` and `reverse` on `this.name` inside the functions of the `computed`
/// option.
pub(crate) struct ComputedWithSideEffect(RuleInfo);

impl ComputedWithSideEffect {
    pub(crate) fn new() -> Self {
        Self(info(
            "computed-with-side-effect",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a Vue computed property changes component state while it is evaluated",
        ))
    }
}

impl Default for ComputedWithSideEffect {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComputedWithSideEffect {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for options in vue::components(cx) {
            let Some(computed) =
                vue::member(options, "computed").and_then(vue::value).filter(|c| c.kind() == OBJECT_EXPR)
            else {
                continue;
            };
            for (name, member_node) in vue::members(computed) {
                let Some(function) = vue::value(member_node) else { continue };
                for node in function.descendants() {
                    let changed = if node.kind() == ASSIGN_EXPR {
                        operation(node)
                            .and_then(|o| member(o.left))
                            .is_some_and(|(o, _)| unparen(o).kind() == THIS_EXPR)
                    } else if node.kind() == CALL_EXPR {
                        callee(node).and_then(member).is_some_and(|(object, method)| {
                            matches!(
                                method,
                                "push" | "pop" | "shift" | "unshift" | "splice" | "sort" | "reverse"
                            ) && member(object).is_some_and(|(o, _)| unparen(o).kind() == THIS_EXPR)
                        })
                    } else {
                        false
                    };
                    if changed {
                        cx.report(node, format!("the computed property `{name}` changes component state"))
                            .emit();
                    }
                }
            }
        }
    }
}
