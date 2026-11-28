use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BOOLEAN_KW, METHOD_DECL, PRIMITIVE_TYPE, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::{has_modifier, is_method, members, owner_type, parameters, return_type};
use crate::scope::{Scopes, type_child};
use crate::types::{Type, declared_type};

/// `boolean equals(Point other)` does not override `Object.equals`: it overloads it.
/// Collections, `Objects.equals` and anything else that holds the value as an `Object` call
/// `equals(Object)`, which still compares identity, so two equal points are never found
/// equal there.
///
/// Reported only when the class declares no `equals(Object)` next to it.
pub(crate) struct EqualsOverload(RuleInfo);

impl EqualsOverload {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-overload",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`equals` takes a parameter that is not `Object`, so it does not override `Object.equals`",
        ))
    }
}

impl Default for EqualsOverload {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsOverload {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for method in cx.nodes_of(METHOD_DECL) {
            if !is_equals_shape(method) || has_modifier(method, STATIC_KW) {
                continue;
            }
            let param = parameters(method)[0];
            let Some(ty) = type_child(param) else { continue };
            if declared_type(&scopes, ty) == Some(Type::Class("java.lang.Object"))
                || crate::decl::name(param).is_none()
            {
                continue;
            }
            let Some(owner) = owner_type(method) else { continue };
            let overrides =
                members(owner).filter(|m| m.kind() == METHOD_DECL && is_equals_shape(*m)).any(|m| {
                    type_child(parameters(m)[0]).and_then(|t| declared_type(&scopes, t))
                        == Some(Type::Class("java.lang.Object"))
                });
            if overrides {
                continue;
            }
            let Some(name) = method.child(tx0_java::kind::NAME) else { continue };
            let shown = cx.text_of(ty).to_owned();
            cx.report(name, format!("`equals({shown})` overloads `equals(Object)` instead of overriding it"))
                .note("collections and `Objects.equals` call `equals(Object)`, which still compares identity")
                .emit();
        }
    }
}

/// Whether a method is `boolean equals(X x)`.
fn is_equals_shape(method: SyntaxNode<'_>) -> bool {
    is_method(method, "equals", 1)
        && return_type(method)
            .is_some_and(|t| t.kind() == PRIMITIVE_TYPE && t.child_token(BOOLEAN_KW).is_some())
}
