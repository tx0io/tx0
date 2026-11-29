use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CAST_EXPR, CATCH_CLAUSE, INSTANCEOF_EXPR, METHOD_DECL, NAME, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{body, is_method, name, parameters};
use crate::syntax::{Call, unparen};

/// `equals(Object other)` that casts `other` without first checking its class throws a
/// `ClassCastException` when it is given an object of another type, where the contract
/// asks for `false`. Collections and `Objects.equals` compare objects of mixed types all
/// the time. `other instanceof Point p` or a `getClass()` comparison checks first.
///
/// Reported are `equals` methods that cast their parameter and contain no `instanceof`, no
/// call of `getClass` or `isInstance`, and no `catch` clause.
pub(crate) struct EqualsUncheckedCast(RuleInfo);

impl EqualsUncheckedCast {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-unchecked-cast",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`equals` casts its argument without checking its type, throwing instead of returning `false`",
        ))
    }
}

impl Default for EqualsUncheckedCast {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsUncheckedCast {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for method in cx.nodes_of(METHOD_DECL) {
            if !is_method(method, "equals", 1) {
                continue;
            }
            let params = parameters(method);
            let is_object =
                crate::scope::type_child(params[0]).and_then(crate::decl::simple_name) == Some(b"Object");
            let Some(param) = name(params[0]).filter(|_| is_object) else { continue };
            let Some(block) = body(method) else { continue };
            let checks = block.descendants().any(|n| {
                n.kind() == INSTANCEOF_EXPR
                    || n.kind() == CATCH_CLAUSE
                    || Call::of(n).is_some_and(|c| {
                        c.named("getClass")
                            || c.named("isInstance")
                            || c.named("equals")
                            || c.named("isAssignableFrom")
                    })
            });
            if checks {
                continue;
            }
            let cast = block.descendants().find(|n| {
                n.kind() == CAST_EXPR
                    && n.children()
                        .nth(1)
                        .map(unparen)
                        .is_some_and(|o| o.kind() == NAME_REF && o.text() == param)
            });
            let Some(cast) = cast else { continue };
            let Some(method_name) = method.child(NAME) else { continue };
            cx.report(cast, "the argument is cast without checking its type")
                .label(method_name, "in this `equals`")
                .note("an object of another type makes this throw instead of returning `false`")
                .emit();
        }
    }
}
