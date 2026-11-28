use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;
use tx0_java::kind::{CLASS_BODY, CLASS_DECL, NAME, NEW_EXPR};

use super::support::{Lines, limit};

/// A long nested class is a class of its own that readers of the outer class have to page
/// through. Moved to its own file, it can be read and tested alone.
///
/// Counted are the lines with code of the class body. Reported is a nested class or
/// anonymous class body with more than the parameter `max-lines`, 25 by default.
pub(crate) struct LongInnerClass(RuleInfo);

impl LongInnerClass {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-inner-class",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a nested or anonymous class has more lines of code than the limit, so it hides a class's worth of logic inside another",
            &[("max-lines", ParamValue::Integer(25), "the most lines of code a nested class may have")],
        ))
    }
}

impl Default for LongInnerClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongInnerClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max-lines");
        let lines = Lines::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if crate::decl::owner_type(class).is_none() {
                continue;
            }
            let Some(body) = class.child(CLASS_BODY) else { continue };
            if lines.code(body) > max {
                found.push(class.child(NAME).unwrap_or(class));
            }
        }
        for expr in cx.nodes_of(NEW_EXPR) {
            let Some(body) = expr.child(CLASS_BODY) else { continue };
            if lines.code(body) > max {
                found.push(expr.child(tx0_java::kind::CLASS_TYPE).unwrap_or(expr));
            }
        }
        found.sort_by_key(|n| n.id());
        for node in found {
            cx.report(node, format!("this nested class has more than {max} lines of code")).emit();
        }
    }
}
