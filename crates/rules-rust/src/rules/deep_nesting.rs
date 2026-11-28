use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_rust::kind::*;

use super::info;
use crate::syntax::{item_name, report_at};

/// Deeply nested code makes the reader keep every enclosing condition in mind at once. Early
/// returns, `?`, `let`-`else` and extracted functions flatten it. Each `if`, `match`, loop
/// and closure inside a function counts as one level; an `else if` stays on the level of
/// its `if`. The first construct beyond the maximum is reported, once per function. The
/// maximum is the parameter `max_depth`, 5 by default.
pub(crate) struct DeepNesting(RuleInfo);

impl DeepNesting {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "deep-nesting",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "control flow is nested deeper than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_depth".to_owned(),
            default: ParamValue::Integer(5),
            description: "the deepest nesting of control flow allowed in a function".to_owned(),
        }];
        Self(info)
    }
}

impl Default for DeepNesting {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeepNesting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_depth")).unwrap_or(usize::MAX);
        let nesting = [IF_EXPR, MATCH_EXPR, LOOP_EXPR, WHILE_EXPR, FOR_EXPR, CLOSURE_EXPR];
        for function in cx.nodes_of(FN) {
            let found = function.descendants().find(|d| {
                if !nesting.contains(&d.kind())
                    || (d.kind() == IF_EXPR && d.parent().is_some_and(|p| p.kind() == IF_EXPR))
                {
                    return false;
                }
                let depth = d
                    .ancestors()
                    .take_while(|a| *a != function)
                    .filter(|a| {
                        nesting.contains(&a.kind())
                            && !(a.kind() == IF_EXPR && a.parent().is_some_and(|p| p.kind() == IF_EXPR))
                    })
                    .count()
                    + 1;
                depth > max && !d.ancestors().take_while(|a| *a != function).any(|a| a.kind() == FN)
            });
            if let Some(node) = found {
                let name = item_name(function).unwrap_or("this function").to_owned();
                let Some(token) = node.first_token() else { continue };
                report_at(
                    cx,
                    token,
                    format!("control flow in `{name}` is nested more than {max} levels deep"),
                )
                .note("flatten it with early returns, `?`, `let`-`else` or helper functions")
                .emit();
            }
        }
    }
}
