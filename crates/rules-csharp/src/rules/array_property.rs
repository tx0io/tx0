use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{NAME, OVERRIDE_KW, PROPERTY_DECL, PUBLIC_KW};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_type, has_modifier, name_text};
use crate::types::{is_array, type_child, type_text};

use super::info;

/// A property that returns an array hands out the array itself: callers can overwrite its
/// elements, or the property has to copy it on every read, which looks cheap and is not. A
/// read-only collection, `IReadOnlyList<T>` or a method that says it copies avoids both.
/// Byte arrays and properties of private or internal types are left alone.
pub(crate) struct ArrayProperty(RuleInfo);

impl ArrayProperty {
    pub(crate) fn new() -> Self {
        Self(info(
            "array-property",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a public property returns an array, whose elements any caller can change",
        ))
    }
}

impl Default for ArrayProperty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ArrayProperty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for prop in cx.nodes_of(PROPERTY_DECL) {
            if !has_modifier(prop, PUBLIC_KW)
                || has_modifier(prop, OVERRIDE_KW)
                || !enclosing_type(prop).is_some_and(|t| has_modifier(t, PUBLIC_KW))
            {
                continue;
            }
            let Some(ty) = type_child(prop).map(type_text) else { continue };
            if is_array(&ty) && ty != "byte[]" {
                let name = name_text(prop);
                cx.report(
                    prop.child(NAME).unwrap_or(prop),
                    format!("the property `{name}` returns an array, `{ty}`"),
                )
                .emit();
            }
        }
    }
}
