use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_ts::kind::{AS_EXPR, COMPUTED_NAME};

use super::info;
use crate::syntax::{Constant, constant, recovered, simple_type_name, unparen};

/// `"draft" as string`, `0 as number`, `false as boolean`: asserting a literal to the
/// primitive type it already has changes nothing a reader or the compiler needs. It can
/// even hide intent, since `as const` or a literal type is often what was meant.
///
/// Computed property names, as `{ ["--gap" as string]: 4 }`, are left alone: there the
/// assertion widens the key so that an object type with fixed keys accepts it.
///
/// The fix drops the assertion. It widens the type of the expression from the literal to
/// the primitive as before, since TypeScript widens literals in the same places, and is
/// offered as unsafe for the places where it does not.
pub(crate) struct LiteralWideningAssertion(RuleInfo);

impl LiteralWideningAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-widening-assertion",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a literal is asserted with `as` to the primitive type it already has",
        ))
    }
}

impl Default for LiteralWideningAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LiteralWideningAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[AS_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(AS_EXPR) {
            let (Some(value), Some(ty)) = (expr.first_child(), expr.children().nth(1)) else { continue };
            let Some(name) = simple_type_name(ty) else { continue };
            let matches = match constant(unparen(value)) {
                Some(Constant::String(_)) => name == "string",
                Some(Constant::Number(_)) => name == "number",
                Some(Constant::Bool(_)) => name == "boolean",
                Some(Constant::BigInt(_)) => name == "bigint",
                _ => false,
            };
            let key = expr.parent().is_some_and(|p| p.kind() == COMPUTED_NAME);
            if !matches || key || recovered(expr) {
                continue;
            }
            let text = cx.text_of(value).to_owned();
            cx.report(expr, format!("this literal already has the type `{name}`"))
                .fix(Applicability::Unsafe, "remove the assertion", vec![replace(expr, text)])
                .emit();
        }
    }
}
