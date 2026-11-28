use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    CLASS_DECL, INTERFACE_DECL, METHOD_DECL, NAME, PUBLIC_KW, STRUCT_DECL, TYPE_PARAM, TYPE_PARAMS,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{has_modifier, name_text};

use super::info;

/// Each type parameter is something a caller has to understand and supply. Beyond two, a
/// generic type or method becomes hard to read at the call site, and the parameters are
/// often better grouped into a type of their own.
pub(crate) struct ManyTypeParameters(RuleInfo);

impl ManyTypeParameters {
    pub(crate) fn new() -> Self {
        Self(info(
            "many-type-parameters",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a public type or method has more than two type parameters",
        ))
    }
}

impl Default for ManyTypeParameters {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyTypeParameters {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [CLASS_DECL, STRUCT_DECL, INTERFACE_DECL, METHOD_DECL] {
            for decl in cx.nodes_of(kind) {
                if !has_modifier(decl, PUBLIC_KW) {
                    continue;
                }
                let count = decl
                    .child(TYPE_PARAMS)
                    .map_or(0, |l| l.children().filter(|p| p.kind() == TYPE_PARAM).count());
                if count > 2 {
                    let name = name_text(decl);
                    cx.report(
                        decl.child(NAME).unwrap_or(decl),
                        format!("`{name}` has {count} type parameters"),
                    )
                    .emit();
                }
            }
        }
    }
}
