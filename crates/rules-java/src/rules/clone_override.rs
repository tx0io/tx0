use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, NAME};

/// `clone` copies fields shallowly, bypasses constructors and depends on every superclass
/// cooperating. A copy constructor or a static factory makes a copy whose construction is
/// visible and checked.
///
/// Reported is a method `clone` without parameters in a class.
pub(crate) struct CloneOverride(RuleInfo);

impl CloneOverride {
    pub(crate) fn new() -> Self {
        Self(info(
            "clone-method-declared",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a class overrides `clone`, whose contract with `Cloneable` is easy to get wrong",
        ))
    }
}

impl Default for CloneOverride {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CloneOverride {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            for method in crate::decl::members(class).filter(|m| crate::decl::is_method(*m, "clone", 0)) {
                found.push(method.child(NAME).unwrap_or(method));
            }
        }
        for name in found {
            cx.report(name, "this class overrides clone").emit();
        }
    }
}
