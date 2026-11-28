use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::METHOD_CALL;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, asserted, one_line, recovered};
use crate::types::{STRING, Type, type_of};

/// `name.equals(5)`, `count.equals(0L)` with `count` an `Integer`: `String` and the boxes
/// of primitives are final, and their `equals` is true only for an object of the same
/// class. Called with a value of another of these classes, or a primitive that boxes to
/// one, it is always false. Usually the argument was meant to be converted first, as in
/// `count.equals(0)` or `name.equals(String.valueOf(5))`.
///
/// Both types must follow from this file: from literals, declarations, casts and
/// operators. Calls among the arguments of an assertion are left alone, since tests check
/// this very contract with them.
pub(crate) struct EqualsUnrelatedType(RuleInfo);

impl EqualsUnrelatedType {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-unrelated-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`equals` compares a string or box with a value of another type, which is never equal",
        ))
    }
}

impl Default for EqualsUnrelatedType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsUnrelatedType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("equals") || call.arg_count() != 1 {
                continue;
            }
            let (Some(receiver), Some(argument)) = (call.receiver, call.arguments().next()) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(left) = type_of(scopes, receiver).and_then(final_value_class) else { continue };
            let Some(right) = type_of(scopes, argument).map(boxed).and_then(final_value_class) else {
                continue;
            };
            if left == right || asserted(expr) || recovered(expr) {
                continue;
            }
            let receiver_text = one_line(cx, receiver);
            let (left, right) = (simple(left), simple(right));
            cx.report(
                expr,
                format!("`{receiver_text}.equals` is always false here: `{left}` and `{right}` objects are never equal"),
            )
            .emit();
        }
    }
}

/// The class of a `String` or a box, which only equals objects of the same class.
fn final_value_class(ty: Type) -> Option<&'static str> {
    match ty {
        Type::Class(name) if ty == STRING || ty.is_boxed() => Some(name),
        _ => None,
    }
}

/// The class a primitive type boxes to, or the type itself.
fn boxed(ty: Type) -> Type {
    match ty {
        Type::Boolean => Type::Class("java.lang.Boolean"),
        Type::Byte => Type::Class("java.lang.Byte"),
        Type::Short => Type::Class("java.lang.Short"),
        Type::Char => Type::Class("java.lang.Character"),
        Type::Int => Type::Class("java.lang.Integer"),
        Type::Long => Type::Class("java.lang.Long"),
        Type::Float => Type::Class("java.lang.Float"),
        Type::Double => Type::Class("java.lang.Double"),
        other => other,
    }
}

fn simple(qualified: &str) -> &str {
    qualified.rsplit('.').next().unwrap_or(qualified)
}
