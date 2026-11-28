use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ACCESSOR, ACCESSOR_LIST, CLASS_DECL, INTERNAL_KW, NAME, PRIVATE_KW, PROPERTY_DECL, PROTECTED_KW,
    PUBLIC_KW,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{enclosing_type, has_modifier, modifiers, name_text};
use crate::types::{type_child, type_text};

use super::info;

/// A collection property is usually changed through the collection: `Items.Add(x)`. A public
/// setter also lets callers swap in another collection, or `null`, behind the owner's back.
/// A getter-only property, initialized once, keeps the collection under the owner's control.
/// `init` accessors and data transfer types marked as records are left alone.
pub(crate) struct SettableCollectionProperty(RuleInfo);

impl SettableCollectionProperty {
    pub(crate) fn new() -> Self {
        Self(info(
            "settable-collection-property",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a public property of a collection type has a public setter, so callers can replace the whole collection",
        ))
    }
}

impl Default for SettableCollectionProperty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SettableCollectionProperty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for prop in cx.nodes_of(PROPERTY_DECL) {
            if !has_modifier(prop, PUBLIC_KW) || enclosing_type(prop).is_none_or(|t| t.kind() != CLASS_DECL) {
                continue;
            }
            let Some(ty) = type_child(prop).map(type_text) else { continue };
            let base = ty.split('<').next().unwrap_or("");
            if !COLLECTIONS.contains(&base) || !ty.contains('<') {
                continue;
            }
            let public_set = prop.child(ACCESSOR_LIST).is_some_and(|l| {
                l.children().filter(|a| a.kind() == ACCESSOR).any(|a| {
                    a.child_tokens().any(|t| t.text() == b"set")
                        && !modifiers(a).any(|t| [PRIVATE_KW, PROTECTED_KW, INTERNAL_KW].contains(&t.kind()))
                })
            });
            if public_set {
                let name = name_text(prop);
                cx.report(
                    prop.child(NAME).unwrap_or(prop),
                    format!("the collection property `{name}` has a public setter"),
                )
                .emit();
            }
        }
    }
}

const COLLECTIONS: [&str; 9] = [
    "List",
    "IList",
    "ICollection",
    "Collection",
    "Dictionary",
    "IDictionary",
    "HashSet",
    "ISet",
    "ObservableCollection",
];
