use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{FIELD_DECL, PUBLIC_KW, READONLY_KW, STATIC_KW, VAR_DECLARATOR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{enclosing_type, has_modifier, name_text};
use crate::types::{is_array, type_child, type_text};

/// `readonly` protects the field, not the array: `Config.Names[0] = "x"` changes the shared
/// array for everyone. An `ImmutableArray`, a `ReadOnlyCollection` or a property returning a
/// copy keeps the elements fixed.
pub(crate) struct ExposedStaticArray(RuleInfo);

impl ExposedStaticArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "exposed-static-array",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a public static readonly array can still have its elements changed by any code",
        ))
    }
}

impl Default for ExposedStaticArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExposedStaticArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for field in cx.nodes_of(FIELD_DECL) {
            if !has_modifier(field, PUBLIC_KW)
                || !has_modifier(field, STATIC_KW)
                || !has_modifier(field, READONLY_KW)
            {
                continue;
            }
            if enclosing_type(field).is_some_and(|t| !has_modifier(t, PUBLIC_KW)) {
                continue;
            }
            let Some(ty) = type_child(field).map(type_text) else { continue };
            if !is_array(&ty) {
                continue;
            }
            for declarator in field.children().filter(|d| d.kind() == VAR_DECLARATOR) {
                let name = name_text(declarator);
                cx.report(
                    declarator,
                    format!("the elements of the public array `{name}` can be changed by any code"),
                )
                .emit();
            }
        }
    }
}
