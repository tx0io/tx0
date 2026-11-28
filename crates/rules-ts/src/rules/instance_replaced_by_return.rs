use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{BLOCK, CONSTRUCTOR, RETURN_STMT, THIS_EXPR};

use super::info;
use crate::syntax::{in_nested_function, recovered, unparen};

/// `constructor() { return { id: 1 }; }`: an object returned from a constructor replaces
/// the instance that `new` created, so the fields and methods of the class are lost, and a
/// primitive returned from one is ignored. Either way the `return` does not do what it
/// seems to.
///
/// `return;` and `return this;` are left alone. A constructor that returns another object
/// on purpose, as a cached instance or a proxy, is a known pattern, which is why the rule is
/// strict.
pub(crate) struct InstanceReplacedByReturn(RuleInfo);

impl InstanceReplacedByReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "instance-replaced-by-return",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a `return` with a value in a constructor replaces or drops the new instance",
        ))
    }
}

impl Default for InstanceReplacedByReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InstanceReplacedByReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONSTRUCTOR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for ctor in cx.nodes_of(CONSTRUCTOR) {
            let Some(body) = ctor.child(BLOCK) else { continue };
            for ret in body.descendants().filter(|n| n.kind() == RETURN_STMT) {
                let Some(value) = ret.first_child() else { continue };
                if in_nested_function(ret, body) || unparen(value).kind() == THIS_EXPR || recovered(ret) {
                    continue;
                }
                cx.report(ret, "this constructor returns a value")
                    .note("an object returned here replaces the new instance, and anything else is ignored")
                    .emit();
            }
        }
    }
}
