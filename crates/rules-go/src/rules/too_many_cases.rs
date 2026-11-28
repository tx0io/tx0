use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{CASE_CLAUSE, SWITCH_STMT, TYPE_SWITCH_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// A switch with dozens of cases is a table written as code: it is long to read, each new
/// value means another case, and cases that share behavior are easy to let drift apart. A
/// map from values to data or functions often says the same more compactly.
///
/// Expression and type switches are checked, and each `case` clause counts, `default`
/// included. The maximum is the parameter `max_cases`, 30 by default.
pub(crate) struct TooManyCases(RuleInfo);

impl TooManyCases {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "too-many-cases",
            Tier::All,
            Level::Warning,
            &["maintainability"],
            "a switch has more cases than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_cases".to_owned(),
            default: ParamValue::Integer(30),
            description: "the most case clauses a switch may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for TooManyCases {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TooManyCases {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_cases")).unwrap_or(usize::MAX);
        for kind in [SWITCH_STMT, TYPE_SWITCH_STMT] {
            for switch in cx.nodes_of(kind) {
                let cases = switch.children().filter(|c| c.kind() == CASE_CLAUSE).count();
                if cases <= max {
                    continue;
                }
                let Some(keyword) = switch.first_token() else { continue };
                let range = keyword.text_range();
                cx.report_span(
                    tx0_diagnostics::Span::new(range.start, range.end),
                    crate::symbol(switch),
                    format!("this switch has {cases} cases, more than {max}"),
                )
                .note("a map from values to data or functions may say the same more compactly")
                .emit();
            }
        }
    }
}
