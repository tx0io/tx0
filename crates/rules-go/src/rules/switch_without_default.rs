use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_go::kind::{CASE_CLAUSE, DEFAULT_KW, SWITCH_KW, SWITCH_STMT, TYPE_SWITCH_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// A `switch` without a `default` case does nothing for values that no case lists. That
/// may be intended, but a reader cannot tell, and a value added later, such as a new
/// constant of an enumeration, silently falls through. A `default`, even one with only a
/// comment, says what happens.
///
/// Reported are expression and type switches with at least one case and no `default`.
/// Many switches list only the values they act on by design, so the rule runs only when
/// every rule is enabled.
pub(crate) struct SwitchWithoutDefault(RuleInfo);

impl SwitchWithoutDefault {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-without-default",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a switch has no `default` case for values that no case lists",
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
        let mut switches: Vec<_> = cx.nodes_of(SWITCH_STMT).collect();
        switches.extend(cx.nodes_of(TYPE_SWITCH_STMT));
        switches.sort_by_key(|s| s.text_range().start);
        for switch in switches {
            let clauses: Vec<_> = switch.children().filter(|c| c.kind() == CASE_CLAUSE).collect();
            if clauses.is_empty() || clauses.iter().any(|c| c.child_token(DEFAULT_KW).is_some()) {
                continue;
            }
            let Some(keyword) = switch.child_token(SWITCH_KW) else { continue };
            let range = keyword.text_range();
            cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(switch),
                "this switch has no `default` case",
            )
            .emit();
        }
    }
}
