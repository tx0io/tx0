use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL, NAME, SYNCHRONIZED_KW, SYNCHRONIZED_STMT};

use crate::decl;

/// Making `writeObject` synchronized only helps if the code that changes the object holds
/// the same lock. When nothing else in the class is synchronized, the lock serializes a
/// consistent copy of nothing in particular and costs a monitor on each write.
///
/// Reported is a synchronized `writeObject` in a class with no other synchronized method or
/// block.
pub(crate) struct LoneSynchronizedWriteObject(RuleInfo);

impl LoneSynchronizedWriteObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "lone-synchronized-write-object",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`writeObject` is the only synchronized code of a class, which guards serialization against changes that nothing else is guarded against",
        ))
    }
}

impl Default for LoneSynchronizedWriteObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoneSynchronizedWriteObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let methods: Vec<_> = decl::members(class).filter(|m| m.kind() == METHOD_DECL).collect();
            let Some(write) = methods
                .iter()
                .find(|m| decl::is_method(**m, "writeObject", 1) && decl::has_modifier(**m, SYNCHRONIZED_KW))
            else {
                continue;
            };
            let others = methods.iter().any(|m| m != write && decl::has_modifier(*m, SYNCHRONIZED_KW))
                || class.descendants().any(|d| d.kind() == SYNCHRONIZED_STMT);
            if !others {
                found.push(*write);
            }
        }
        for method in found {
            cx.report(
                method.child(NAME).unwrap_or(method),
                "nothing else in this class takes the lock writeObject takes",
            )
            .emit();
        }
    }
}
