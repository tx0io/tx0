use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FIELD_DECL, NAME};

/// In `class Node { Node node; }` the field's name says only what the class already says,
/// and `node.node` reads like a typo. A name that says what the field is for helps more.
///
/// Reported is a field whose name equals the name of its class, ignoring case.
pub(crate) struct FieldNamedLikeClass(RuleInfo);

impl FieldNamedLikeClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "field-named-like-class",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a field has the name of the class that declares it, apart from case",
        ))
    }
}

impl Default for FieldNamedLikeClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FieldNamedLikeClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            let Some(owner) = crate::decl::owner_type(field) else { continue };
            let Some(class) = crate::decl::name(owner) else { continue };
            for declarator in field.children().filter(|d| d.kind() == DECLARATOR) {
                if let Some(name) = declarator.child(NAME).filter(|n| n.text().eq_ignore_ascii_case(class)) {
                    found.push(name);
                }
            }
        }
        for name in found {
            cx.report(name, "this field is named like its class").emit();
        }
    }
}
