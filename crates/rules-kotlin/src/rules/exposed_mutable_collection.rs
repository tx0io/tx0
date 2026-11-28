use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `val items = mutableListOf<Item>()` in a public API hands every caller the right to add
/// and remove items. A private mutable property with a read-only `List` view keeps changes
/// inside the class.
pub(crate) struct ExposedMutableCollection(RuleInfo);

impl ExposedMutableCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-mutable-collection",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a public property holds a mutable collection, so callers can change it behind the class's back",
        ))
    }
}

impl Default for ExposedMutableCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExposedMutableCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if is_local(decl) || enclosing_class(decl).is_none_or(|c| c.kind() != CLASS_DECL) {
                continue;
            }
            if [PRIVATE_KW, PROTECTED_KW, INTERNAL_KW, OVERRIDE_KW].iter().any(|k| has_modifier(decl, *k)) {
                continue;
            }
            let declared = declared_type(decl).and_then(type_name);
            let created = initializer(decl).map(unparen).and_then(Call::of).and_then(Call::name);
            let mutable = |n: &str| {
                matches!(
                    n,
                    "MutableList"
                        | "MutableSet"
                        | "MutableMap"
                        | "ArrayList"
                        | "HashMap"
                        | "HashSet"
                        | "LinkedHashMap"
                        | "LinkedHashSet"
                        | "mutableListOf"
                        | "mutableSetOf"
                        | "mutableMapOf"
                        | "arrayListOf"
                        | "hashMapOf"
                        | "hashSetOf"
                )
            };
            let shown = match declared {
                Some(t) => mutable(t),
                None => created.is_some_and(mutable),
            };
            if !shown {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            cx.report(name, format!("the public `{}` lets callers change the collection", text(name)))
                .note("keep the mutable collection private and expose a read-only view")
                .emit();
        }
    }
}
