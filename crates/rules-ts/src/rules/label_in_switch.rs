use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CASE_CLAUSE, DEFAULT_CLAUSE, LABELED_STMT};

use super::info;

/// `case 1: other: foo();` labels the statement `foo()` with `other`; it is not a case and
/// matches no value. Such a label is usually a `case` whose keyword was lost.
///
/// Reported are labeled statements directly in a `case` or `default` clause, unless the
/// labeled statement is a block or loop, which a `break` with the label can leave.
pub(crate) struct LabelInSwitch(RuleInfo);

impl LabelInSwitch {
    pub(crate) fn new() -> Self {
        Self(info(
            "label-in-switch",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a label stands directly in a `case` of a `switch`, where it reads like another `case`",
        ))
    }
}

impl Default for LabelInSwitch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LabelInSwitch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for label in cx.nodes_of(LABELED_STMT) {
            let body = label.children().nth(1);
            let jump_target = body
                .is_some_and(|b| b.kind() == tx0_ts::kind::BLOCK || crate::syntax::LOOPS.contains(&b.kind()));
            if !jump_target
                && label.parent().is_some_and(|p| p.kind() == CASE_CLAUSE || p.kind() == DEFAULT_CLAUSE)
            {
                let name = label.first_child().unwrap_or(label);
                cx.report(name, "this label in a `case` is not a case and matches nothing").emit();
            }
        }
    }
}
