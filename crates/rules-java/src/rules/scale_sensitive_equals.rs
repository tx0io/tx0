use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{asserted, calls_named, one_line};
use crate::types::{Type, type_of};

/// `price.equals(limit)` on `BigDecimal` compares the scale as well as the value:
/// `new BigDecimal("2.0").equals(new BigDecimal("2.00"))` is false. `compareTo(...) == 0`
/// compares the numbers.
///
/// Reported when the receiver is known to be a `BigDecimal`; calls in assertions are left
/// alone, since tests may check the scale on purpose.
pub(crate) struct ScaleSensitiveEquals(RuleInfo);

impl ScaleSensitiveEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "scale-sensitive-equals",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`BigDecimal.equals` is used, which also compares the scale, so `2.0` and `2.00` differ",
        ))
    }
}

impl Default for ScaleSensitiveEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ScaleSensitiveEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["equals"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["equals"]) {
            if !call.named("equals") || call.arg_count() != 1 || asserted(expr) {
                continue;
            }
            let Some(receiver) = call.receiver else { continue };
            if type_of(&scopes, receiver) != Some(Type::Class("java.math.BigDecimal")) {
                continue;
            }
            let text = one_line(cx, receiver);
            cx.report(expr, format!("`{text}.equals(...)` also compares the scale"))
                .note("`compareTo(...) == 0` compares only the numbers")
                .emit();
        }
    }
}
