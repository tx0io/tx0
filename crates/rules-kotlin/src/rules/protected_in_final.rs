use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// Only subclasses can use a `protected` member, and a class that is neither `open`, `abstract`
/// nor `sealed`, or an object, has none. The modifier then means `private` and suggests an
/// extension point that does not exist.
pub(crate) struct ProtectedInFinal(RuleInfo);

impl ProtectedInFinal {
    pub(crate) fn new() -> Self {
        Self(info(
            "protected-in-final-class",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a member of a final class or an object is `protected`, which acts as `private` there",
        ))
    }
}

impl Default for ProtectedInFinal {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ProtectedInFinal {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for body in cx.nodes_of(CLASS_BODY) {
            let Some(owner) = body.parent() else { continue };
            let fixed = match owner.kind() {
                OBJECT_DECL => true,
                CLASS_DECL => {
                    owner.child_token(INTERFACE_KW).is_none()
                        && ![OPEN_KW, ABSTRACT_KW, SEALED_KW, ENUM_KW].iter().any(|k| has_modifier(owner, *k))
                        && annotations(owner).is_empty()
                }
                _ => false,
            };
            if !fixed {
                continue;
            }
            for member in body.children().filter(|c| matches!(c.kind(), FUN_DECL | PROPERTY_DECL)) {
                if !has_modifier(member, PROTECTED_KW) || has_modifier(member, OVERRIDE_KW) {
                    continue;
                }
                let Some(at) = member.child(NAME) else { continue };
                cx.report(at, format!("`{}` is `protected` in a type that has no subclasses", text(at)))
                    .note("make it `private`")
                    .emit();
            }
        }
    }
}
