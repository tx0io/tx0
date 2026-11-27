use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_BODY, CLASS_DECL, CLASS_TYPE, METHOD_DECL, NEW_EXPR, STATIC_KW};

use crate::decl;

/// A class whose methods and fields are all static needs no instance: everything is
/// reached through the class. Creating one suggests that the author thought it held state.
///
/// Reported is an instance creation, without a class body, of a class declared in this
/// file without supertypes whose members are all static, with at least one method.
pub(crate) struct UtilityClassInstance(RuleInfo);

impl UtilityClassInstance {
    pub(crate) fn new() -> Self {
        Self(info(
            "utility-class-instance",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "an object is created of a class of this file that has only static members, so the object serves no purpose",
        ))
    }
}

impl Default for UtilityClassInstance {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UtilityClassInstance {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(NEW_EXPR) {
            if expr.child(CLASS_BODY).is_some() {
                continue;
            }
            let Some(ty) = expr.child(CLASS_TYPE) else { continue };
            if ty.child_tokens().filter(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind())).count() != 1 {
                continue;
            }
            let Some(name) = decl::simple_name(ty) else { continue };
            let Some(class) = super::local_types::declared(cx, name).filter(|c| c.kind() == CLASS_DECL)
            else {
                continue;
            };
            if !super::local_types::stands_alone(class) {
                continue;
            }
            let members: Vec<_> = decl::members(class)
                .filter(|m| {
                    m.kind() != tx0_java::kind::CONSTRUCTOR_DECL && m.kind() != tx0_java::kind::SEMICOLON
                })
                .collect();
            let all_static = !members.is_empty()
                && members.iter().all(|m| {
                    decl::has_modifier(*m, STATIC_KW)
                        || (m.kind() == tx0_java::kind::INITIALIZER && m.child_token(STATIC_KW).is_some())
                });
            if all_static && members.iter().any(|m| m.kind() == METHOD_DECL) {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "this class has only static members; its instance is never needed").emit();
        }
    }
}
