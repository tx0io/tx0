use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL, FINAL_KW, METHOD_DECL, PRIVATE_KW, STATIC_KW, THIS_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{has_modifier, members, name, owner_type, parameters};
use crate::syntax::{Call, is_body};

/// A constructor that calls a method its subclasses can override runs the subclass's
/// version before the subclass's own constructor has run: the override sees its fields
/// still at their defaults, `null` and zero, and may fail or record wrong state.
///
/// Reported are calls, without a receiver or on `this`, of methods the class itself
/// declares that are neither `private`, `final` nor `static`, in constructors of classes
/// that are not `final`.
pub(crate) struct OverridableCallInConstructor(RuleInfo);

impl OverridableCallInConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "overridable-call-in-constructor",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a constructor calls a method that a subclass can override before the subclass is set up",
        ))
    }
}

impl Default for OverridableCallInConstructor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OverridableCallInConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONSTRUCTOR_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for constructor in cx.nodes_of(CONSTRUCTOR_DECL) {
            let Some(class) = owner_type(constructor).filter(|c| c.kind() == CLASS_DECL) else { continue };
            if has_modifier(class, FINAL_KW) {
                continue;
            }
            let overridable: Vec<_> = members(class)
                .filter(|m| {
                    m.kind() == METHOD_DECL
                        && !has_modifier(*m, PRIVATE_KW)
                        && !has_modifier(*m, FINAL_KW)
                        && !has_modifier(*m, STATIC_KW)
                })
                .collect();
            if overridable.is_empty() {
                continue;
            }
            for expr in constructor.descendants() {
                let Some(call) = Call::of(expr) else { continue };
                let own = call.receiver.is_none_or(|r| r.kind() == THIS_EXPR && r.first_child().is_none());
                if !own || expr.ancestors().take_while(|a| *a != constructor).any(is_body) {
                    continue;
                }
                let count = call.arg_count();
                let target = overridable
                    .iter()
                    .find(|m| name(**m) == Some(call.name.text()) && parameters(**m).len() == count);
                let Some(target) = target else { continue };
                let method = String::from_utf8_lossy(call.name.text()).into_owned();
                let kind = if has_modifier(*target, ABSTRACT_KW) { "abstract" } else { "overridable" };
                cx.report(expr, format!("the constructor calls the {kind} method `{method}`"))
                    .note("a subclass's override runs before the subclass's fields are set")
                    .emit();
            }
        }
    }
}
