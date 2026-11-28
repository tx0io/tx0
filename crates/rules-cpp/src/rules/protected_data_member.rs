use tx0_cpp::kind::{CLASS_SPEC, INIT_DECLARATOR};

use crate::cxx::{Access, class_members};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Protected data is visible to all derived classes, which can then break the class's
/// invariants and depend on its layout. Private data with protected member functions keeps
/// that control in one place.
pub(crate) struct ProtectedDataMember(RuleInfo);

impl ProtectedDataMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "protected-data-member",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a class has data members that are `protected`, which every derived class can change",
        ))
    }
}

impl Default for ProtectedDataMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ProtectedDataMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("protected") {
            return;
        }
        for class in cx.nodes_of(CLASS_SPEC) {
            for member in class_members(class) {
                if member.access != Access::Protected || !member.is_data() {
                    continue;
                }
                let Some(at) = member.node.child(INIT_DECLARATOR) else { continue };
                cx.report(at, "this data member is `protected`")
                    .note("make it private and give derived classes member functions instead")
                    .emit();
            }
        }
    }
}
