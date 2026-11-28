use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, PUBLIC_KW};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{has_modifier, members, name_text};

/// An abstract class cannot be instantiated, so its constructors are called only by
/// subclasses: `protected` says so, where `public` suggests otherwise.
pub(crate) struct PublicAbstractConstructor(RuleInfo);

impl PublicAbstractConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-abstract-constructor",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an abstract class has a public constructor, which only subclasses can call",
        ))
    }
}

impl Default for PublicAbstractConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicAbstractConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(CLASS_DECL) {
            if !has_modifier(decl, ABSTRACT_KW) {
                continue;
            }
            for ctor in members(decl).filter(|m| m.kind() == CONSTRUCTOR_DECL && has_modifier(*m, PUBLIC_KW))
            {
                let name = name_text(decl);
                cx.report(ctor, format!("the abstract class `{name}` has a public constructor"))
                    .note("make it protected")
                    .emit();
            }
        }
    }
}
