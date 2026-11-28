use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ABSTRACT_KW, BASE_LIST, CLASS_DECL, CONST_KW, CONSTRUCTOR_DECL, DELEGATE_DECL, ENUM_DECL, FIELD_DECL,
    METHOD_DECL, NAME, PARAM_LIST, PRIVATE_KW, PROPERTY_DECL, STATIC_KW,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{TYPE_DECLS, has_modifier, has_word_modifier, members, name_text};

/// A class whose members are all static is never meant to be instantiated; declaring it
/// `static` says so and lets the compiler refuse instances and instance members. Classes
/// that inherit, are abstract, partial, or have no members are left alone.
pub(crate) struct StaticHolderClass(RuleInfo);

impl StaticHolderClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-holder-class",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a class has only static members but is not declared `static`",
        ))
    }
}

impl Default for StaticHolderClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticHolderClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(CLASS_DECL) {
            if has_modifier(decl, STATIC_KW)
                || has_modifier(decl, ABSTRACT_KW)
                || has_word_modifier(decl, "partial")
                || decl.child(BASE_LIST).is_some()
                || decl.child(PARAM_LIST).is_some()
            {
                continue;
            }
            let all: Vec<SyntaxNode<'_>> = members(decl).collect();
            let methods = all
                .iter()
                .filter(|m| m.kind() == METHOD_DECL || m.kind() == PROPERTY_DECL || m.kind() == FIELD_DECL)
                .count();
            if methods == 0 {
                continue;
            }
            let only_static = all.iter().all(|m| {
                let kind = m.kind();
                if TYPE_DECLS.contains(&kind) || kind == ENUM_DECL || kind == DELEGATE_DECL {
                    return true;
                }
                if kind == CONSTRUCTOR_DECL {
                    return has_modifier(*m, PRIVATE_KW) || has_modifier(*m, STATIC_KW);
                }
                has_modifier(*m, STATIC_KW) || has_modifier(*m, CONST_KW)
            });
            if only_static {
                let name = name_text(decl);
                cx.report(
                    decl.child(NAME).unwrap_or(decl),
                    format!("`{name}` has only static members but is not static"),
                )
                .emit();
            }
        }
    }
}
