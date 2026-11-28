use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::CONDITIONAL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::recovered;
use crate::types::{Type, type_of};

/// `Object value = flag ? count : ratio;` with an `Integer` and a `Double` does not keep
/// the `Integer`: when both branches are numeric boxes of different classes, the
/// conditional operator unboxes them and promotes to the wider type, as the language
/// specification's rules for numeric conditional expressions say. The result is a `Double`
/// even when `flag` is true, and a `null` in either branch throws a
/// `NullPointerException`.
///
/// Reported is a conditional expression whose two branches have numeric box types that
/// differ, as far as this file shows.
pub(crate) struct MixedBoxConditional(RuleInfo);

impl MixedBoxConditional {
    pub(crate) fn new() -> Self {
        Self(info(
            "mixed-box-conditional",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a conditional expression mixes different numeric boxes, so both are unboxed and converted",
        ))
    }
}

impl Default for MixedBoxConditional {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MixedBoxConditional {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let mut branches = expr.children().skip(1);
            let (Some(then), Some(otherwise)) = (branches.next(), branches.next()) else { continue };
            let (Some(a), Some(b)) = (type_of(&scopes, then), type_of(&scopes, otherwise)) else { continue };
            let numeric = |t: Type| t.is_boxed() && t != Type::Class("java.lang.Boolean");
            if numeric(a) && numeric(b) && a != b && !recovered(expr) {
                found.push((expr, a, b));
            }
        }
        for (expr, a, b) in found {
            let name = |t: Type| match t {
                Type::Class(q) => q.rsplit('.').next().unwrap_or(q).to_owned(),
                _ => String::new(),
            };
            cx.report(
                expr,
                format!(
                    "`{}` and `{}` branches are unboxed and converted to one numeric type",
                    name(a),
                    name(b)
                ),
            )
            .emit();
        }
    }
}
