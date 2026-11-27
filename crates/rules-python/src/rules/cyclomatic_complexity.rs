use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::limited;
use crate::metrics::{Functions, name_of, name_span};

/// A function with many branches has many paths through it, each of which needs to be
/// understood and tested. The cyclomatic complexity counts them: one, plus one for each
/// `if`, `elif`, `for`, `while`, `except` and `case`, each `and` and `or`, each
/// conditional expression, and each `for` and `if` of a comprehension, lambdas included.
/// Nested functions and classes are counted on their own.
///
/// The limit is the parameter `max`, 20 by default.
pub(crate) struct CyclomaticComplexity(RuleInfo);

impl CyclomaticComplexity {
    pub(crate) fn new() -> Self {
        Self(limited(
            "cyclomatic-complexity",
            Tier::Recommended,
            "a function has more independent paths than the limit",
            "max",
            20,
            "the highest cyclomatic complexity a function may have",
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
        let limit = u32::try_from(cx.integer("max")).unwrap_or(u32::MAX);
        let functions = Functions::of(cx);
        for facts in functions.iter().filter(|f| f.complexity > limit) {
            let def = cx.tree().node(facts.def);
            let complexity = facts.complexity;
            let name = name_of(def);
            cx.report_span(
                name_span(def),
                crate::symbol(def),
                format!("`{name}` has a cyclomatic complexity of {complexity}, above the limit of {limit}"),
            )
            .note("split it into smaller functions")
            .emit();
        }
    }
}
