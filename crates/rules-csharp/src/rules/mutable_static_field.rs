use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CONST_KW, FIELD_DECL, PUBLIC_KW, READONLY_KW, STATIC_KW, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{enclosing_type, has_modifier, name_text};

/// A `public static` field that is not `readonly` or `const` is global mutable state: any
/// code can change it at any time, from any thread. A property, or `readonly`, controls who
/// writes it.
pub(crate) struct MutableStaticField(RuleInfo);

impl MutableStaticField {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-static-field",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a public static field can be changed by any code",
        ))
    }
}

impl Default for MutableStaticField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutableStaticField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            if !has_modifier(field, PUBLIC_KW)
                || !has_modifier(field, STATIC_KW)
                || has_modifier(field, READONLY_KW)
                || has_modifier(field, CONST_KW)
            {
                continue;
            }
            if enclosing_type(field).is_some_and(|t| !has_modifier(t, PUBLIC_KW)) {
                continue;
            }
            for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let name = name_text(declarator);
                cx.report(declarator, format!("the public static field `{name}` can be changed by any code"))
                    .emit();
            }
        }
    }
}
