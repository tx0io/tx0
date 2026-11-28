use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CONST_KW, FIELD_DECL, NAME, READONLY_KW, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use crate::syntax::{bool_value, has_modifier, int_value, is_null, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// Fields start as zero, `false` or `null` before any constructor runs. Initializing them to
/// that value again adds code that the runtime executes for every instance and a line that
/// says nothing. Constants and `readonly` fields are left alone.
pub(crate) struct DefaultValueInitializer(RuleInfo);

impl DefaultValueInitializer {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-value-initializer",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a field is explicitly initialized to the default value of its type, which it has anyway",
        ))
    }
}

impl Default for DefaultValueInitializer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultValueInitializer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            if has_modifier(field, CONST_KW) || has_modifier(field, READONLY_KW) {
                continue;
            }
            let ty = type_child(field).map(type_text).unwrap_or_default();
            for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let Some(init) = declarator.children().filter(|c| c.kind() != NAME).last() else { continue };
                let default = (is_null(init) && !ty.ends_with('?'))
                    || (bool_value(init) == Some(false) && ty == "bool")
                    || (int_value(init) == Some(0) && crate::types::is_integral(&ty));
                if default {
                    let name = name_text(declarator);
                    cx.report(init, format!("`{name}` is initialized to the value it has by default")).emit();
                }
            }
        }
    }
}
