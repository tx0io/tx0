use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BASE_CLAUSE, BASE_SPEC, CLASS_SPEC};
use tx0_rule::{Context, Rule};

use super::info;

/// Several base classes bring ambiguous names, diamonds that need virtual inheritance, and
/// layouts that casts must adjust for. Composition, or deriving from one class and
/// implementing interfaces through members, keeps the hierarchy simple.
pub(crate) struct MultipleInheritance(RuleInfo);

impl MultipleInheritance {
    pub(crate) fn new() -> Self {
        Self(info(
            "multiple-inheritance",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a class derives from more than one base class",
        ))
    }
}

impl Default for MultipleInheritance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MultipleInheritance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_SPEC) {
            let Some(clause) = class.child(BASE_CLAUSE) else { continue };
            let count = clause.children().filter(|c| c.kind() == BASE_SPEC).count();
            if count < 2 {
                continue;
            }
            cx.report(clause, format!("the class derives from {count} base classes"))
                .note("prefer one base class and composition")
                .emit();
        }
    }
}
