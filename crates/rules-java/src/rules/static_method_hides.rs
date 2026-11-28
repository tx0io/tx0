use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, METHOD_DECL, NAME, STATIC_KW};

use crate::decl;

/// Static methods are not overridden but hidden: `Parent p = new Child(); p.make()` calls
/// the parent's. A subclass method with the same signature reads as an override and is
/// not one.
///
/// Reported is a static method of a class whose superclass, declared in this file, has a
/// static method with the same name and number of parameters.
pub(crate) struct StaticMethodHides(RuleInfo);

impl StaticMethodHides {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-method-hides",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a static method has the name and parameter count of a static method of its superclass in this file, so which one runs depends on the declared type, not the object",
        ))
    }
}

impl Default for StaticMethodHides {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticMethodHides {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(parent) = class
                .child(EXTENDS_CLAUSE)
                .and_then(|c| c.children().next())
                .and_then(decl::simple_name)
                .and_then(|n| super::local_types::declared(cx, n))
            else {
                continue;
            };
            for method in
                decl::members(class).filter(|m| m.kind() == METHOD_DECL && decl::has_modifier(*m, STATIC_KW))
            {
                let name = decl::name(method);
                let count = decl::parameters(method).len();
                let hides = decl::members(parent).any(|m| {
                    m.kind() == METHOD_DECL
                        && decl::has_modifier(m, STATIC_KW)
                        && decl::name(m) == name
                        && decl::parameters(m).len() == count
                });
                if hides {
                    found.push(method.child(NAME).unwrap_or(method));
                }
            }
        }
        for name in found {
            cx.report(name, "this static method hides one of the superclass").emit();
        }
    }
}
