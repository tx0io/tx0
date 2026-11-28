use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CASE_LABEL, DEFAULT_LABEL, DISCARD_PATTERN, SWITCH_SECTION, SWITCH_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::report_token;

use super::info;

/// A `switch` without `default` silently does nothing for values nobody thought of, such as
/// an enum member added later. A `default` that throws or states that nothing is to be done
/// makes the decision visible.
pub(crate) struct SwitchWithoutDefault(RuleInfo);

impl SwitchWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-without-default",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `switch` statement has no `default` section",
        ))
    }
}

impl Default for SwitchWithoutDefault {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwitchWithoutDefault {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["switch"]) {
            return;
        }
        for stmt in cx.nodes_of(SWITCH_STMT) {
            let sections = stmt.children().filter(|s| s.kind() == SWITCH_SECTION);
            let has_default = sections.flat_map(tx0_syntax::SyntaxNode::children).any(|l| {
                l.kind() == DEFAULT_LABEL
                    || (l.kind() == CASE_LABEL && l.children().any(|p| p.kind() == DISCARD_PATTERN))
            });
            if !has_default {
                let Some(keyword) = stmt.first_token() else { continue };
                report_token(cx, keyword, stmt, "this `switch` has no `default` section").emit();
            }
        }
    }
}
