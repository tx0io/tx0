use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::support::info_with;
use tx0_java::kind::NAME;

use super::metrics::{FileMeasures, NESTING, methods};
use super::support::{Lines, limit};

/// Each of length, branching and nesting alone can be fine; together they mark a method
/// that has grown to hold several jobs and that every change has to understand whole.
///
/// Reported is a method whose body has more lines of code than `max-lines`, a cyclomatic
/// complexity above `max-complexity`, and a control statement nested at least `max-nesting`
/// deep, all three at once.
pub(crate) struct BrainMethod(RuleInfo);

impl BrainMethod {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "brain-method",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a method is long, branches a lot and nests deeply at once, the mark of a method that does the work of several",
            &[
                (
                    "max-lines",
                    ParamValue::Integer(65),
                    "the lines of code above which a method counts as long",
                ),
                (
                    "max-complexity",
                    ParamValue::Integer(15),
                    "the cyclomatic complexity above which a method counts as branching a lot",
                ),
                (
                    "max-nesting",
                    ParamValue::Integer(4),
                    "the nesting depth at or above which a method counts as deeply nested",
                ),
            ],
        ))
    }
}

impl Default for BrainMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BrainMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let (max_lines, max_complexity, max_nesting) =
            (limit(cx, "max-lines"), limit(cx, "max-complexity"), limit(cx, "max-nesting"));
        let lines = Lines::of(cx);
        let long: Vec<_> = methods(cx)
            .into_iter()
            .filter(|m| m.child(tx0_java::kind::BLOCK).is_some_and(|b| lines.code(b) > max_lines))
            .collect();
        if long.is_empty() {
            return;
        }
        let measures = FileMeasures::of(cx);
        let mut found = Vec::new();
        for method in long {
            let Some(body) = method.child(tx0_java::kind::BLOCK) else { continue };
            let Some((_, m)) = measures.methods.iter().find(|(id, _)| *id == method.id()) else { continue };
            if m.cyclomatic <= max_complexity {
                continue;
            }
            let deep = body.descendants().filter(|d| NESTING.contains(&d.kind())).any(|d| {
                let depth = 1 + d
                    .ancestors()
                    .take_while(|a| *a != body && !crate::syntax::is_body(*a))
                    .filter(|a| NESTING.contains(&a.kind()))
                    .count();
                depth >= max_nesting
            });
            if deep {
                found.push(method.child(NAME).unwrap_or(method));
            }
        }
        for node in found {
            cx.report(node, "this method is long, branchy and deeply nested at once").emit();
        }
    }
}
