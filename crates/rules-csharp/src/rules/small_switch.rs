use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CASE_LABEL, CONSTANT_PATTERN, SWITCH_SECTION, SWITCH_STMT, WHEN_CLAUSE};
use tx0_rule::{Context, Rule};

use crate::syntax::report_token;

use super::info;

/// A `switch` with one or two sections is an `if` or an `if`/`else` written at more length.
/// Switches with patterns or `when` clauses are left alone.
pub(crate) struct SmallSwitch(RuleInfo);

impl SmallSwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "small-switch",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `switch` statement has fewer than three sections and reads more simply as an `if`",
        ))
    }
}

impl Default for SmallSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SmallSwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["switch"]) {
            return;
        }
        for stmt in cx.nodes_of(SWITCH_STMT) {
            let sections: Vec<_> = stmt.children().filter(|s| s.kind() == SWITCH_SECTION).collect();
            if sections.is_empty() || sections.len() >= 3 {
                continue;
            }
            let patterns =
                sections.iter().flat_map(|s| s.children()).filter(|l| l.kind() == CASE_LABEL).any(|l| {
                    l.child(WHEN_CLAUSE).is_some() || l.children().any(|p| p.kind() != CONSTANT_PATTERN)
                });
            if patterns {
                continue;
            }
            let Some(keyword) = stmt.first_token() else { continue };
            report_token(cx, keyword, stmt, format!("this `switch` has only {} section(s)", sections.len()))
                .emit();
        }
    }
}
