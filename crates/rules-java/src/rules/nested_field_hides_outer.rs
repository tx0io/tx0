use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FIELD_DECL, NAME};

use crate::decl;

/// Inside the nested class, the name refers to its own field; the enclosing class's field
/// needs `Outer.this.name`. A reader moving code between the two easily picks the wrong
/// one.
///
/// Reported is a field of a nested class with the name of a field of the class around it.
pub(crate) struct NestedFieldHidesOuter(RuleInfo);

impl NestedFieldHidesOuter {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-field-hides-outer",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a nested class declares a field with the name of a field of its enclosing class, so the simple name means different fields inside and outside",
        ))
    }
}

impl Default for NestedFieldHidesOuter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedFieldHidesOuter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let fields_of = |owner: tx0_syntax::SyntaxNode<'_>| -> Vec<Vec<u8>> {
            decl::members(owner)
                .filter(|m| m.kind() == FIELD_DECL)
                .flat_map(|f| {
                    f.children()
                        .filter(|d| d.kind() == DECLARATOR)
                        .filter_map(|d| d.child(NAME))
                        .map(|n| n.text().to_vec())
                        .collect::<Vec<_>>()
                })
                .collect()
        };
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            let Some(inner) = decl::owner_type(field) else { continue };
            let Some(outer) = decl::owner_type(inner) else { continue };
            let outer_fields = fields_of(outer);
            for name in field.children().filter(|d| d.kind() == DECLARATOR).filter_map(|d| d.child(NAME)) {
                if name.text() != b"serialVersionUID" && outer_fields.iter().any(|f| f == name.text()) {
                    found.push(name);
                }
            }
        }
        for name in found {
            cx.report(name, "the enclosing class has a field of this name").emit();
        }
    }
}
