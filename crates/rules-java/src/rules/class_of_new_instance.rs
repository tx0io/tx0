use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_BODY, NEW_EXPR};

use super::support::calls_named;
use crate::syntax::unparen;

/// `new Parser().getClass()` builds a whole object, with whatever its constructor does,
/// to get a `Class` that the literal `Parser.class` names directly.
///
/// Reported is `getClass()` called on an instance creation without a class body.
pub(crate) struct ClassOfNewInstance(RuleInfo);

impl ClassOfNewInstance {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-of-new-instance",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "an instance is built just to read its Class object",
        ))
    }
}

impl Default for ClassOfNewInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassOfNewInstance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["getClass"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["getClass"]) {
            let Some(receiver) = call.receiver.map(unparen) else { continue };
            if receiver.kind() == NEW_EXPR && receiver.child(CLASS_BODY).is_none() && call.arg_count() == 0 {
                found.push((node, "an object is created only for its class; a class literal names it"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
