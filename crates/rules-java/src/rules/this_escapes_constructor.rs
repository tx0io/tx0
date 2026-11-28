use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ARG_LIST, ASSIGN_EXPR, CONSTRUCTOR_DECL, STATIC_KW, THIS_EXPR};

use crate::scope::Scopes;

/// Code that receives `this` from a constructor can call the object before its fields are
/// set, and another thread can see it half built. Registering the object after
/// construction, in a factory method, avoids both.
///
/// Reported is `this` passed as an argument to a method or constructor, or stored in a
/// static field, inside a constructor.
pub(crate) struct ThisEscapesConstructor(RuleInfo);

impl ThisEscapesConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "this-leaked-during-construction",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a constructor hands `this` to other code before the object is fully built",
        ))
    }
}

impl Default for ThisEscapesConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThisEscapesConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for this in cx.nodes_of(THIS_EXPR) {
            if this.first_child().is_some() {
                continue;
            }
            if !crate::syntax::enclosing(this).any(|a| a.kind() == CONSTRUCTOR_DECL) {
                continue;
            }
            let Some(parent) = this.parent() else { continue };
            let passed = parent.kind() == ARG_LIST
                && !parent.parent().and_then(crate::syntax::Call::of).is_some_and(|c| {
                    c.name.kind() == tx0_java::kind::THIS_KW || c.name.kind() == tx0_java::kind::SUPER_KW
                });
            let stored = parent.kind() == ASSIGN_EXPR
                && parent.children().nth(1) == Some(this)
                && parent
                    .first_child()
                    .and_then(|t| scopes.variable_of(t))
                    .is_some_and(|v| v.has_modifier(STATIC_KW));
            if passed || stored {
                found.push(this);
            }
        }
        for this in found {
            cx.report(this, "`this` leaves the constructor before the object is fully built").emit();
        }
    }
}
