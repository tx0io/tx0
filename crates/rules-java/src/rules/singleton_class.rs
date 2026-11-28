use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, CONSTRUCTOR_DECL, FIELD_DECL, METHOD_DECL, NAME, PRIVATE_KW, STATIC_KW};

use crate::decl;

/// A singleton is global state behind a method: every caller depends on it, tests cannot
/// replace it, and its lifetime is that of the class loader. Passing the instance to the
/// code that needs it keeps those choices open.
///
/// Reported is a class whose constructors are all private and that declares a static
/// field of its own type and a static method without parameters that returns its own type.
pub(crate) struct SingletonClass(RuleInfo);

impl SingletonClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "singleton-class",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a class is written as a singleton, with a private constructor and a static method that hands out its one instance",
        ))
    }
}

impl Default for SingletonClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingletonClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(name) = decl::name(class) else { continue };
            let members: Vec<_> = decl::members(class).collect();
            let ctors: Vec<_> = members.iter().filter(|m| m.kind() == CONSTRUCTOR_DECL).collect();
            if ctors.is_empty() || !ctors.iter().all(|c| decl::has_modifier(**c, PRIVATE_KW)) {
                continue;
            }
            let own = |n: tx0_syntax::SyntaxNode<'_>| {
                crate::scope::type_child(n).and_then(decl::simple_name) == Some(name)
            };
            let field = members
                .iter()
                .any(|m| m.kind() == FIELD_DECL && decl::has_modifier(*m, STATIC_KW) && own(*m));
            let getter = members.iter().any(|m| {
                m.kind() == METHOD_DECL
                    && decl::has_modifier(*m, STATIC_KW)
                    && decl::parameters(*m).is_empty()
                    && own(*m)
            });
            if field && getter {
                found.push(class);
            }
        }
        for class in found {
            cx.report(class.child(NAME).unwrap_or(class), "this class hands out a single global instance")
                .emit();
        }
    }
}
