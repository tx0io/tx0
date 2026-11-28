use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{CLASS_BODY, CLASS_TYPE};
use tx0_rule::{Context, Rule, Triggers};

use super::support::{Lines, info_with, limit};

/// An anonymous class is read in the middle of the code that creates it, has no name to
/// say what it is for, and cannot be tested on its own. A long one is easier to follow as
/// a named class.
///
/// Counted are the lines of code of the class body. A class above the parameter
/// `max-lines`, 40 by default, is reported.
pub(crate) struct LongAnonymousClass(RuleInfo);

impl LongAnonymousClass {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-anonymous-class",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an anonymous class has more lines of code than the limit",
            &[("max-lines", ParamValue::Integer(40), "the most lines of code an anonymous class may have")],
        ))
    }
}

impl Default for LongAnonymousClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongAnonymousClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max-lines");
        let lines = Lines::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(tx0_java::kind::NEW_EXPR) {
            let Some(body) = expr.child(CLASS_BODY) else { continue };
            let count = lines.code(body);
            if count > max {
                found.push((expr, count));
            }
        }
        for (expr, count) in found {
            let at = expr.child(CLASS_TYPE).unwrap_or(expr);
            cx.report(at, format!("this anonymous class has {count} lines of code, more than {max}")).emit();
        }
    }
}
