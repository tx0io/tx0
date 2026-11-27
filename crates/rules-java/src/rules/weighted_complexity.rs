use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::NAME;
use tx0_rule::{Context, Rule};

use super::metrics::FileMeasures;
use super::support::{info_with, limit, name_of};

/// Branches inside branches cost a reader more than branches one after another. This
/// measure weighs each branch by how deep it is nested:
///
/// - each `if`, conditional expression, `switch`, loop and `catch` adds one, plus one for
///   every such structure and lambda around it;
/// - each `else`, and each `else if`, adds one;
/// - each run of one logical operator adds one, so `a && b && c` adds one and
///   `a && b || c` adds two;
/// - each `break` or `continue` to a label adds one.
///
/// A method above the parameter `max`, 15 by default, is reported.
pub(crate) struct WeightedComplexity(RuleInfo);

impl WeightedComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "nesting-weighted-complexity",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a method's branches, weighted by how deep they are nested, add up past the limit",
            &[("max", ParamValue::Integer(15), "the highest nesting-weighted complexity a method may have")],
        ))
    }
}

impl Default for WeightedComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeightedComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let measures = FileMeasures::of(cx);
        let tree = cx.tree();
        for (method, measured) in &measures.methods {
            let (method, value) = (tree.node(*method), measured.weighted);
            if value <= max {
                continue;
            }
            let name = name_of(method).unwrap_or("this method").to_owned();
            cx.report(
                method.child(NAME).unwrap_or(method),
                format!("`{name}` has a nesting-weighted complexity of {value}, more than {max}"),
            )
            .emit();
        }
    }
}
