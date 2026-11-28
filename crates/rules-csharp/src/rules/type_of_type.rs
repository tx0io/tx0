use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::TYPEOF_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls_named, one_line, unparen};

/// `typeof(Order).GetType()` is not `typeof(Order)` but the runtime's class for type objects,
/// the same for every type. Comparisons with it are always false. `typeof(Order)` alone was
/// meant.
pub(crate) struct TypeOfType(RuleInfo);

impl TypeOfType {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-of-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`GetType()` is called on a `Type`, which gives the type of type objects",
        ))
    }
}

impl Default for TypeOfType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeOfType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["GetType"]) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            if call.arg_count() == 0 && receiver.kind() == TYPEOF_EXPR {
                let shown = one_line(cx, receiver);
                cx.report(
                    call.node,
                    format!("`{shown}.GetType()` is the type of type objects, not `{shown}`"),
                )
                .emit();
            }
        }
    }
}
