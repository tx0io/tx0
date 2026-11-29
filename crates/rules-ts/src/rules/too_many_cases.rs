use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CASE_CLAUSE, SWITCH_STMT};

use super::{info, shape};

/// A switch with a great many cases is hard to read and tends to grow further. A lookup
/// table, a map from keys to handlers or polymorphism usually expresses it more compactly.
///
/// Each `case` label counts, also when several share one body; the `default` clause does
/// not. The limit is the parameter `max` (30 by default).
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
        info.params = vec![shape::integer_param("max", 30, "the most `case` labels in one switch")];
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = shape::limit(cx, "max");
        for switch in cx.nodes_of(SWITCH_STMT) {
            let count = switch.children().filter(|c| c.kind() == CASE_CLAUSE).count();
            if count <= max {
                continue;
            }
            let Some(keyword) = switch.first_token() else { continue };
            let message = format!("this switch has {count} cases, more than {max}");
            cx.report_span(shape::span_of(keyword), crate::symbol(switch), message).emit();
        }
    }
}
