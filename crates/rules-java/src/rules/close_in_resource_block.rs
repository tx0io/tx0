use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::RESOURCE;

use super::support::calls_named;
use crate::scope::{Scopes, VarKind};

/// A resource declared in the head of a `try` is closed when the block ends. A call of
/// `close()` on it inside the block closes it a second time, and code after the call in the
/// block works with a closed resource.
///
/// Reported is `close()` on a resource variable of the `try` it is in.
pub(crate) struct CloseInResourceBlock(RuleInfo);

impl CloseInResourceBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "close-in-resource-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a resource of try-with-resources is also closed by hand inside the block",
        ))
    }
}

impl Default for CloseInResourceBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CloseInResourceBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["close"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["close"]) {
            if call.arg_count() != 0 {
                continue;
            }
            let Some(var) = call.receiver.and_then(|r| scopes.variable_of(r)) else { continue };
            if var.kind == VarKind::Resource && var.node.kind() == RESOURCE {
                found.push((
                    node,
                    "this resource is closed when the `try` ends; closing it here is redundant",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
