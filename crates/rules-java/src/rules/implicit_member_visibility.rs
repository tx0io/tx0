use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    CLASS_DECL, DECLARATOR, ENUM_DECL, FIELD_DECL, NAME, PRIVATE_KW, PROTECTED_KW, PUBLIC_KW,
};

use crate::decl;

/// A field without `private`, `protected` or `public` is visible to every class of the
/// package. That is rarely meant; more often the modifier was forgotten.
///
/// Reported is a field of a class or enum without an access modifier and not marked by an
/// annotation, which may tell a framework or a test to reach it.
pub(crate) struct ImplicitMemberVisibility(RuleInfo);

impl ImplicitMemberVisibility {
    pub(crate) fn new() -> Self {
        Self(info(
            "implicit-member-visibility",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a field of a class has no access modifier, so it is visible to the whole package without saying so",
        ))
    }
}

impl Default for ImplicitMemberVisibility {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImplicitMemberVisibility {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            if !decl::owner_type(field).is_some_and(|o| o.kind() == CLASS_DECL || o.kind() == ENUM_DECL) {
                continue;
            }
            if [PRIVATE_KW, PROTECTED_KW, PUBLIC_KW].iter().any(|k| decl::has_modifier(field, *k))
                || decl::annotations(field).next().is_some()
            {
                continue;
            }
            if let Some(name) = field.children().find(|d| d.kind() == DECLARATOR).and_then(|d| d.child(NAME))
            {
                found.push(name);
            }
        }
        for name in found {
            cx.report(name, "this field has no access modifier").emit();
        }
    }
}
