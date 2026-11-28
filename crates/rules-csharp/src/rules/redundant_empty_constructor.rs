use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    BLOCK, CLASS_DECL, CONSTRUCTOR_DECL, CTOR_INITIALIZER, PARAM, PARAM_LIST, PUBLIC_KW, STATIC_KW,
};
use tx0_rule::{Context, Rule};

use crate::syntax::{attributes, has_modifier, members};

use super::info;

/// Without any constructor, a class gets a public parameterless one that does nothing. An
/// explicit one with the same shape adds lines and nothing else, unless it carries
/// attributes or documentation.
pub(crate) struct RedundantEmptyConstructor(RuleInfo);

impl RedundantEmptyConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-empty-constructor",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a class has a single public parameterless constructor with an empty body, which the compiler would generate",
        ))
    }
}

impl Default for RedundantEmptyConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantEmptyConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for class in cx.nodes_of(CLASS_DECL) {
            if class.child(PARAM_LIST).is_some() {
                continue;
            }
            let ctors: Vec<_> = members(class)
                .filter(|m| m.kind() == CONSTRUCTOR_DECL && !has_modifier(*m, STATIC_KW))
                .collect();
            let [ctor] = ctors.as_slice() else { continue };
            let ctor = *ctor;
            let empty_params =
                !ctor.child(PARAM_LIST).is_some_and(|l| l.children().any(|p| p.kind() == PARAM));
            let empty_body = ctor.child(BLOCK).is_some_and(|b| {
                b.children().next().is_none()
                    && !b.tokens().skip(1).any(|t| t.leading_trivia().any(|p| p.text().starts_with(b"/")))
            });
            let documented =
                ctor.first_token().is_some_and(|t| t.leading_trivia().any(|p| p.text().starts_with(b"///")));
            if has_modifier(ctor, PUBLIC_KW)
                && empty_params
                && empty_body
                && ctor.child(CTOR_INITIALIZER).is_none()
                && attributes(ctor).is_empty()
                && !documented
            {
                cx.report(ctor, "this empty constructor is the one the compiler would generate").emit();
            }
        }
    }
}
