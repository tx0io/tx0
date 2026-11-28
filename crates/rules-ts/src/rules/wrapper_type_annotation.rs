use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::TYPE_REF;

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{recovered, simple_type_name};

/// `name: String`, `count: Number`: the capitalized names are the types of the wrapper
/// objects that `new String(...)` creates, not of the primitive values. They accept
/// primitives too, but a value of type `String` cannot be passed where `string` is
/// expected, and the type admits wrapper objects that behave differently in conditions
/// and comparisons.
///
/// `String`, `Number`, `Boolean`, `Symbol` and `BigInt` are reported where they are not a
/// type the file declares. The fix lowercases the name and is safe.
pub(crate) struct WrapperTypeAnnotation(RuleInfo);

impl WrapperTypeAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "wrapper-type-annotation",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a type is written as `String`, `Number` or another wrapper object instead of the primitive",
        ))
    }
}

impl Default for WrapperTypeAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WrapperTypeAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TYPE_REF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for ty in cx.nodes_of(TYPE_REF) {
            let Some(name @ ("String" | "Number" | "Boolean" | "Symbol" | "BigInt")) = simple_type_name(ty)
            else {
                continue;
            };
            let Some(token) = ty.first_token() else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if matches!(scopes.resolve_token(token), Target::Variable(_)) || recovered(ty) {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            cx.report(ty, format!("`{name}` is the type of wrapper objects; the primitive is `{lower}`"))
                .fix(Applicability::Safe, format!("use `{lower}`"), vec![replace(ty, lower.clone())])
                .emit();
        }
    }
}
