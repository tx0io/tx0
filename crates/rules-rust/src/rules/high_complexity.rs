use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_rust::kind::*;

use super::info;
use crate::syntax::item_name;

/// A function with many decisions has many paths, each of which needs to be understood and
/// tested. The complexity counted here is one, plus one for each `if`, `while`, `for`,
/// `loop`, `&&`, `||` and `?`, and for each `match` arm beyond the first. Closures count
/// toward the function they are in; nested functions count for themselves. The maximum is
/// the parameter `max_complexity`, 20 by default.
pub(crate) struct HighComplexity(RuleInfo);

impl HighComplexity {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "high-complexity",
            Tier::Recommended,
            Level::Warning,
            &["maintainability"],
            "a function has more decision points than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_complexity".to_owned(),
            default: ParamValue::Integer(20),
            description: "the highest cyclomatic complexity a function may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for HighComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HighComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_complexity")).unwrap_or(usize::MAX);
        for function in cx.nodes_of(FN) {
            let mut complexity = 1usize;
            for d in function.descendants() {
                if d.ancestors().take_while(|a| *a != function).any(|a| a.kind() == FN) {
                    continue;
                }
                complexity += match d.kind() {
                    IF_EXPR | WHILE_EXPR | FOR_EXPR | LOOP_EXPR | TRY_EXPR => 1,
                    MATCH_ARM_LIST => {
                        d.children().filter(|c| c.kind() == MATCH_ARM).count().saturating_sub(1)
                    }
                    BIN_EXPR => d.child_tokens().filter(|t| t.kind() == AMP2 || t.kind() == PIPE2).count(),
                    _ => 0,
                };
            }
            if complexity > max {
                let name = item_name(function).unwrap_or("this function").to_owned();
                cx.report(
                    function.child(NAME).unwrap_or(function),
                    format!("`{name}` has a complexity of {complexity}, more than {max}"),
                )
                .note("split the decisions into smaller functions")
                .emit();
            }
        }
    }
}
