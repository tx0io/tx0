use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, INTERFACE_DECL, NAME};

/// Members of an interface are implicitly public and static, so a class declared there is
/// part of the interface's contract for every implementer, whether it belongs there or
/// not. A class of its own keeps the interface about behaviour.
///
/// Reported is a class, not an enum or record, declared in the body of an interface.
pub(crate) struct ClassInInterface(RuleInfo);

impl ClassInInterface {
    pub(crate) fn new() -> Self {
        Self(info(
            "class-in-interface",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a class is declared inside an interface, which makes it public and static and couples every implementation to it",
        ))
    }
}

impl Default for ClassInInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassInInterface {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if crate::decl::owner_type(class).is_some_and(|o| o.kind() == INTERFACE_DECL) {
                found.push(class.child(NAME).unwrap_or(class));
            }
        }
        for name in found {
            cx.report(name, "this class is declared inside an interface").emit();
        }
    }
}
