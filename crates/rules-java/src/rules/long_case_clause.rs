use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{SWITCH_GROUP, SWITCH_LABEL, SWITCH_RULE};
use tx0_rule::{Context, Rule};

use super::support::{Lines, info_with, limit};

/// A `case` with a long body hides the shape of its `switch`: the other cases scroll out of
/// sight while one is read. A method for the body keeps the `switch` a table of choices.
///
/// Counted are the lines of code after a label, up to the next label. A case above the
/// parameter `max-lines`, 20 by default, is reported at its label.
pub(crate) struct LongCaseClause(RuleInfo);

impl LongCaseClause {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-case-clause",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a `case` of a `switch` has more lines of code than the limit",
            &[("max-lines", ParamValue::Integer(20), "the most lines of code a case may have")],
        ))
    }
}

impl Default for LongCaseClause {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongCaseClause {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max-lines");
        let lines = Lines::of(cx);
        let mut found = Vec::new();
        for kind in [SWITCH_GROUP, SWITCH_RULE] {
            for case in cx.nodes_of(kind) {
                let Some(label) = case.child(SWITCH_LABEL) else { continue };
                let count: usize =
                    case.children().filter(|c| c.kind() != SWITCH_LABEL).map(|c| lines.code(c)).sum();
                if count > max {
                    found.push((label, count));
                }
            }
        }
        found.sort_by_key(|(l, _)| l.id());
        for (label, count) in found {
            cx.report(label, format!("this case has {count} lines of code, more than {max}")).emit();
        }
    }
}
