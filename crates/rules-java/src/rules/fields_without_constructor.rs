use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{
    ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, DECLARATOR, FIELD_DECL, FINAL_KW, NAME, PRIVATE_KW, STATIC_KW,
};

use crate::decl;

/// A class with private fields that nothing initializes and no constructor hands out
/// objects whose fields are `null` or 0 until some method happens to set them. A
/// constructor that takes the values, or initializers, make the starting state explicit.
///
/// Reported is a class without supertypes, annotations or constructors that has a private,
/// non-final instance field without initializer, apart from serialization and injection
/// fields marked by an annotation.
pub(crate) struct FieldsWithoutConstructor(RuleInfo);

impl FieldsWithoutConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "fields-without-constructor",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class has private fields without initializers and no constructor, so every new instance starts with them at their default values",
        ))
    }
}

impl Default for FieldsWithoutConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FieldsWithoutConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if decl::annotations(class).next().is_some()
                || decl::has_modifier(class, ABSTRACT_KW)
                || decl::supertypes(class).next().is_some()
            {
                continue;
            }
            if decl::members(class).any(|m| m.kind() == CONSTRUCTOR_DECL) {
                continue;
            }
            let field = decl::members(class).find(|m| {
                m.kind() == FIELD_DECL
                    && decl::has_modifier(*m, PRIVATE_KW)
                    && !decl::has_modifier(*m, STATIC_KW)
                    && !decl::has_modifier(*m, FINAL_KW)
                    && decl::annotations(*m).next().is_none()
                    && m.children()
                        .filter(|d| d.kind() == DECLARATOR)
                        .any(|d| d.child_token(tx0_java::kind::EQ).is_none())
            });
            if field.is_some() {
                found.push(class);
            }
        }
        for class in found {
            cx.report(
                class.child(NAME).unwrap_or(class),
                "this class has uninitialized private fields and no constructor",
            )
            .emit();
        }
    }
}
