use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, LOCAL_VAR_DECL, NAME, VAR_TYPE};

/// A variable named `_` cannot be read, so its type only takes up room; `var _` declares
/// the same.
///
/// Reported is a local variable, `for` variable or resource named `_` with a type other
/// than `var`.
pub(crate) struct TypedUnnamedVariable(RuleInfo);

impl TypedUnnamedVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "typed-unnamed-variable",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a variable named `_` is declared with an explicit type, which says nothing since it is never used",
        ))
    }
}

impl Default for TypedUnnamedVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypedUnnamedVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for local in cx.nodes_of(LOCAL_VAR_DECL) {
            let Some(ty) = crate::scope::type_child(local) else { continue };
            if ty.kind() == VAR_TYPE {
                continue;
            }
            let unnamed = local
                .children()
                .filter(|d| d.kind() == DECLARATOR)
                .all(|d| d.child(NAME).is_some_and(|n| n.text() == b"_"));
            if unnamed {
                found.push(ty);
            }
        }
        for ty in found {
            cx.report(ty, "the type of an unnamed variable says nothing; `var` would do").emit();
        }
    }
}
