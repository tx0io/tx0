use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `var items = mutableListOf<Int>()` can be reassigned and changed in place. One of the two
/// is enough: a `val` with a mutable collection, or a `var` with a read-only one.
pub(crate) struct MutableCollectionInVar(RuleInfo);

impl MutableCollectionInVar {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutable-collection-in-var",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `var` holds a mutable collection, so it can change in two ways",
        ))
    }
}

impl Default for MutableCollectionInVar {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutableCollectionInVar {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(PROPERTY_DECL) {
            if decl.child_token(VAR_KW).is_none()
                || has_modifier(decl, LATEINIT_KW)
                || decl.child(PROPERTY_DELEGATE).is_some()
            {
                continue;
            }
            let created = initializer(decl).map(unparen).and_then(Call::of).and_then(Call::name);
            if !created.is_some_and(|n| {
                matches!(
                    n,
                    "mutableListOf"
                        | "mutableSetOf"
                        | "mutableMapOf"
                        | "arrayListOf"
                        | "hashMapOf"
                        | "hashSetOf"
                )
            }) {
                continue;
            }
            let Some(name) = decl.child(NAME) else { continue };
            cx.report(name, format!("`{}` is a `var` holding a mutable collection", text(name)))
                .note("use `val`, or a read-only collection")
                .emit();
        }
    }
}
