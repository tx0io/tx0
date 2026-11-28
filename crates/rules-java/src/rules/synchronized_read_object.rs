use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{METHOD_DECL, SYNCHRONIZED_KW};

use crate::decl;

/// While `readObject` runs, the object being read is not yet visible to any other
/// thread, so locking it guards nothing and only costs time. If other state needs
/// guarding, a lock on that state says so.
///
/// Reported is a `synchronized` method `readObject` with one parameter.
pub(crate) struct SynchronizedReadObject(RuleInfo);

impl SynchronizedReadObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "synchronized-read-object",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "readObject is synchronized, although no other thread can see the object it reads",
        ))
    }
}

impl Default for SynchronizedReadObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SynchronizedReadObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            if decl::is_method(method, "readObject", 1) && decl::has_modifier(method, SYNCHRONIZED_KW) {
                found.push((
                    method.child(tx0_java::kind::NAME).unwrap_or(method),
                    "no other thread can see the object while `readObject` runs",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
