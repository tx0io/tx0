use tx0_cpp::kind::{CLASS_SPEC, NAME};

use crate::cxx::class_members;
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// A class with very many member functions usually mixes responsibilities and is hard to
/// change safely. The parameter `max` sets the number of member functions a class may
/// declare.
pub(crate) struct ClassMemberCount(RuleInfo);

impl ClassMemberCount {
    pub(crate) fn new() -> Self {
        Self(super::info_with(
            "class-member-count",
            Tier::Strict,
            &["maintainability"],
            "a class declares more member functions than the limit, which suggests it does several jobs",
            &[("max", 35, "member functions a class may declare")],
        ))
    }
}

impl Default for ClassMemberCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ClassMemberCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for class in cx.nodes_of(CLASS_SPEC) {
            let count = class_members(class).iter().filter(|m| m.function.is_some()).count();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let Some(name) = class.child(NAME) else { continue };
            cx.report(name, format!("the class declares {count} member functions, more than {max}"))
                .note("split it into classes with one responsibility each")
                .emit();
        }
    }
}
