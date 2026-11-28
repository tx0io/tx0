use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{CASE_CLAUSE, DEFAULT_KW, SWITCH_BODY, SWITCH_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// A `switch` without `default` silently does nothing for values none of its cases
/// list. A `default` that handles them, even by throwing, says what happens to the rest.
pub(crate) struct SwitchWithoutDefault(RuleInfo);

impl SwitchWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-without-default",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a switch has no default case",
        ))
    }
}

impl Rule for SwitchWithoutDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(SWITCH_STMT)
            .filter(|s| {
                s.child(SWITCH_BODY).is_some_and(|b| {
                    let clauses: Vec<_> = b.children().filter(|c| c.kind() == CASE_CLAUSE).collect();
                    !clauses.is_empty()
                        && !clauses.iter().any(|c| c.first_token().is_some_and(|t| t.kind() == DEFAULT_KW))
                })
            })
            .collect();
        for node in found {
            let symbol = crate::symbol(node);
            cx.report_span(crate::syntax::keyword_span(node), symbol, "this switch has no default case")
                .note("say what happens to the values no case lists")
                .emit();
        }
    }
}
