use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, METHOD_DECL, NAME, NAME_TOKENS, STATIC_KW};
use tx0_syntax::SyntaxNode;

use crate::decl;

/// Static methods are not overridden but hidden: `Parent p = new Child(); p.make()` calls
/// the parent's. A subclass method with the same signature reads as an override and is
/// not one.
///
/// Reported is a static method of a class whose superclass, declared in this file, has a
/// static method with the same name and number of parameters. A superclass named with its
/// package, or with the simple name of the class itself, as in
/// `class StringUtils extends org.apache.commons.lang3.StringUtils`, is another class than
/// the one in this file and is not looked at.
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
            let Some(written) = class.child(EXTENDS_CLAUSE).and_then(|c| c.children().next()) else {
                continue;
            };
            if qualified_by_package(written) {
                continue;
            }
            let Some(parent) = decl::simple_name(written).and_then(|n| super::local_types::declared(cx, n))
            else {
                continue;
            };
            if parent == class {
                continue;
            }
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

/// Whether a type is written with a package before it, as `org.example.Base`: a first name
/// in lower case is a package by convention.
fn qualified_by_package(ty: SyntaxNode<'_>) -> bool {
    let mut names = ty.tokens().filter(|t| NAME_TOKENS.contains(t.kind()));
    let first = names.next();
    names.next().is_some() && first.is_some_and(|t| t.text().first().is_some_and(u8::is_ascii_lowercase))
}
