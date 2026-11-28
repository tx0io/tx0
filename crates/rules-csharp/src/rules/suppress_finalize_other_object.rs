use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::THIS_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{calls_named, enclosing_body, name, unparen};

use super::info;

/// `GC.SuppressFinalize(obj)` removes the finalizer of `obj`. In a `Dispose` method that is
/// meant to stop the object's own finalizer, passing another object leaves the own finalizer
/// in place and may stop a finalizer that still had work to do. The rule reports calls inside
/// a method named `Dispose` or `DisposeAsync` whose argument is not `this`.
pub(crate) struct SuppressFinalizeOtherObject(RuleInfo);

impl SuppressFinalizeOtherObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "suppress-finalize-other-object",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`GC.SuppressFinalize` is called with something other than `this`",
        ))
    }
}

impl Default for SuppressFinalizeOtherObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SuppressFinalizeOtherObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["SuppressFinalize"]) {
            if !call.receiver_is(&["GC", "System.GC"]) {
                continue;
            }
            let Some(arg) = call.arguments().next().map(unparen) else { continue };
            if arg.kind() == THIS_EXPR {
                continue;
            }
            let in_dispose = enclosing_body(call.node)
                .and_then(name)
                .is_some_and(|n| n == b"Dispose" || n == b"DisposeAsync");
            if in_dispose {
                cx.report(call.node, "`GC.SuppressFinalize` is given another object than `this`").emit();
            }
        }
    }
}
