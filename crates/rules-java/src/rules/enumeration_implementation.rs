use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, NAME};

use crate::decl;

/// `Enumeration` predates the collections framework. `Iterator` has the same role, shorter
/// method names and a `remove`, and works with the enhanced `for` loop through `Iterable`.
///
/// Reported is a class that names `Enumeration` among the interfaces it implements.
pub(crate) struct EnumerationImplementation(RuleInfo);

impl EnumerationImplementation {
    pub(crate) fn new() -> Self {
        Self(info(
            "legacy-enumeration-class",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a class implements the legacy `Enumeration` interface, which `Iterator` replaced",
        ))
    }
}

impl Default for EnumerationImplementation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumerationImplementation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if decl::has_supertype(class, "Enumeration") {
                found.push(class);
            }
        }
        for class in found {
            cx.report(
                class.child(NAME).unwrap_or(class),
                "this class implements Enumeration rather than Iterator",
            )
            .emit();
        }
    }
}
