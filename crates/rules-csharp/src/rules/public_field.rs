use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CLASS_DECL, CONST_KW, FIELD_DECL, PUBLIC_KW, READONLY_KW, STATIC_KW, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{enclosing_type, has_modifier, name_text};

/// A public field ties every caller to the representation: it cannot later validate, notify
/// or compute without breaking them. A property costs nothing and keeps that open. Fields of
/// structs, constants and `readonly` fields are left alone.
pub(crate) struct PublicField(RuleInfo);

impl PublicField {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-field",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an instance field of a class is public",
        ))
    }
}

impl Default for PublicField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            if !has_modifier(field, PUBLIC_KW)
                || has_modifier(field, STATIC_KW)
                || has_modifier(field, CONST_KW)
                || has_modifier(field, READONLY_KW)
            {
                continue;
            }
            if enclosing_type(field).is_none_or(|t| t.kind() != CLASS_DECL) {
                continue;
            }
            for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let name = name_text(declarator);
                cx.report(declarator, format!("the field `{name}` is public"))
                    .note("make it a property")
                    .emit();
            }
        }
    }
}
