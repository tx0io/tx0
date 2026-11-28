use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL, NAME};

use super::facts::{annotation_value, annotations_named};
use crate::decl;

/// `TestNG` finds a data provider by its name, the `name` of `@DataProvider` or else the
/// method's name. Two with the same name in a class make the choice depend on `TestNG`'s
/// internals.
///
/// Reported is every data provider of a class after the first with the same name.
pub(crate) struct DuplicateDataProvider(RuleInfo);

impl DuplicateDataProvider {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-data-provider",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "two TestNG data providers of a class have the same name, so tests that ask for it get one of them",
        ))
    }
}

impl Default for DuplicateDataProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateDataProvider {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let mut seen: Vec<String> = Vec::new();
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                let Some(annotation) = annotations_named(method, &["DataProvider"]).into_iter().next() else {
                    continue;
                };
                let name = annotation_value(annotation, "name")
                    .and_then(super::support::string_value)
                    .unwrap_or_else(|| decl::name_text(method));
                if seen.contains(&name) {
                    found.push(method);
                } else {
                    seen.push(name);
                }
            }
        }
        for method in found {
            cx.report(
                method.child(NAME).unwrap_or(method),
                "another data provider of this class has the same name",
            )
            .emit();
        }
    }
}
