use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, FIELD_DECL, METHOD_DECL, NAME};

use crate::decl;

/// An abstract class mixes what subclasses must provide with what it provides itself.
/// Without abstract methods it forces nothing, and `abstract` only prevents instances; with
/// only abstract methods and no state, an interface says the same and allows implementing
/// several.
///
/// Reported is an abstract class without supertypes that declares no abstract method but
/// some other member, or that declares only abstract methods, no fields and no
/// constructors.
pub(crate) struct AbstractClassShape(RuleInfo);

impl AbstractClassShape {
    pub(crate) fn new() -> Self {
        Self(info(
            "abstract-class-shape",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an abstract class declares no abstract method, or nothing but abstract methods, so it is a plain class or an interface in disguise",
        ))
    }
}

impl Default for AbstractClassShape {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AbstractClassShape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_modifier(class, ABSTRACT_KW)
                || decl::supertypes(class).next().is_some()
                || decl::annotations(class).next().is_some()
            {
                continue;
            }
            let members: Vec<_> =
                decl::members(class).filter(|m| m.kind() != tx0_java::kind::SEMICOLON).collect();
            if members.is_empty() {
                continue;
            }
            let abstract_methods = members
                .iter()
                .filter(|m| m.kind() == METHOD_DECL && decl::has_modifier(**m, ABSTRACT_KW))
                .count();
            let state = members.iter().any(|m| m.kind() == FIELD_DECL || m.kind() == CONSTRUCTOR_DECL);
            if abstract_methods == 0 {
                found.push((class, "this abstract class has no abstract method"));
            } else if abstract_methods == members.len() && !state {
                found.push((class, "this abstract class has only abstract methods, as an interface would"));
            }
        }
        for (class, message) in found {
            cx.report(class.child(NAME).unwrap_or(class), message).emit();
        }
    }
}
