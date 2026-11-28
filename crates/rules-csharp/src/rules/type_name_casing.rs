use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    CLASS_DECL, DELEGATE_DECL, ENUM_DECL, INTERFACE_DECL, NAME, RECORD_DECL, STRUCT_DECL,
};
use tx0_rule::{Context, Rule};

use crate::syntax::name_text;

use super::info;

/// .NET names types in `PascalCase`. A type named in lowercase reads like a local variable and
/// clashes with the names of variables of that type.
pub(crate) struct TypeNameCasing(RuleInfo);

impl TypeNameCasing {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-name-casing",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a type's name starts with a lowercase letter",
        ))
    }
}

impl Default for TypeNameCasing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeNameCasing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CLASS_DECL, STRUCT_DECL, INTERFACE_DECL, RECORD_DECL, ENUM_DECL, DELEGATE_DECL] {
            for decl in cx.nodes_of(kind) {
                let name = name_text(decl);
                if name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
                    cx.report(
                        decl.child(NAME).unwrap_or(decl),
                        format!("the type `{name}` does not start with a capital letter"),
                    )
                    .emit();
                }
            }
        }
    }
}
