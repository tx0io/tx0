use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::NAME;
use tx0_rule::{Context, Rule};

use super::metrics::FileMeasures;
use super::support::{info_with, limit, name_of};

/// The cyclomatic complexity of a method counts the paths through it: one, plus one for
/// every `if`, loop, `catch`, conditional expression, `case` label other than `default`,
/// pattern guard, `&&` and `||`. A method with many paths needs many tests to cover them
/// and is easy to break. Code in classes declared inside the method is measured with those
/// classes; lambdas count with the method.
///
/// The limit is the parameter `max`, 20 by default.
pub(crate) struct CyclomaticComplexity(RuleInfo);

impl CyclomaticComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "cyclomatic-complexity",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a method has more independent paths through it than the limit",
            &[("max", ParamValue::Integer(20), "the highest cyclomatic complexity a method may have")],
        ))
    }
}

impl Default for CyclomaticComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CyclomaticComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let measures = FileMeasures::of(cx);
        let tree = cx.tree();
        for (method, measured) in &measures.methods {
            let (method, value) = (tree.node(*method), measured.cyclomatic);
            if value <= max {
                continue;
            }
            let name = name_of(method).unwrap_or("this method").to_owned();
            cx.report(
                method.child(NAME).unwrap_or(method),
                format!("`{name}` has a cyclomatic complexity of {value}, more than {max}"),
            )
            .emit();
        }
    }
}
