use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BINARY_EXPR, EQ2, EQ3, NEQ, NEQ2, PAREN_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, calls, int_value};

/// `strcmp($a, $b) == 1`: the string comparison functions return a negative number, zero
/// or a positive number, not exactly -1 or 1, so a comparison with 1 or -1 misses most of
/// the cases it means. `< 0` and `> 0` are what was meant.
pub(crate) struct ComparisonResultAsOne(RuleInfo);

impl ComparisonResultAsOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparison-result-as-one",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of a string comparison function is compared with 1 or -1",
        ))
    }
}

const COMPARE: [&str; 7] =
    ["strcmp", "strcasecmp", "strncmp", "strncasecmp", "strnatcmp", "strnatcasecmp", "substr_compare"];

impl Rule for ComparisonResultAsOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<Call<'_>> = calls(cx).filter(|c| COMPARE.contains(&c.name())).collect();
        for call in found {
            let mut node = call.node;
            while let Some(p) = node.parent().filter(|p| p.kind() == PAREN_EXPR) {
                node = p;
            }
            let Some(parent) = node.parent().filter(|p| p.kind() == BINARY_EXPR) else { continue };
            if !parent.child_tokens().next().is_some_and(|t| matches!(t.kind(), EQ2 | EQ3 | NEQ | NEQ2)) {
                continue;
            }
            let Some(other) = parent.children().find(|c| *c != node) else { continue };
            let Some(value) = int_value(other).filter(|v| v.abs() == 1) else { continue };
            let name = call.name().to_owned();
            let op = if value > 0 { "> 0" } else { "< 0" };
            cx.report(parent, format!("`{name}` is compared with {value}"))
                .note(format!("`{name}` returns any negative or positive number; compare with `{op}`"))
                .emit();
        }
    }
}
