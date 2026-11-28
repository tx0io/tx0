use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CASE_CLAUSE, COMM_CLAUSE, DEFAULT_KW, SELECT_STMT, SWITCH_STMT, TYPE_SWITCH_STMT};
use tx0_rule::{Context, Rule};

use super::info;

/// A `default` case between other cases is easy to overlook when reading which case
/// handles a value, though it applies only when none of the others does. By convention it
/// comes first or last.
///
/// Reported is a `default` case of a `switch`, type switch or `select` that is neither the
/// first nor the last case.
pub(crate) struct DefaultCaseInMiddle(RuleInfo);

impl DefaultCaseInMiddle {
    pub(crate) fn new() -> Self {
        Self(info(
            "default-case-in-middle",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the `default` case stands between other cases instead of first or last",
        ))
    }
}

impl Default for DefaultCaseInMiddle {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DefaultCaseInMiddle {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("default:") {
            return;
        }
        for kind in [SWITCH_STMT, TYPE_SWITCH_STMT, SELECT_STMT] {
            for stmt in cx.nodes_of(kind) {
                let cases: Vec<_> =
                    stmt.children().filter(|c| c.kind() == CASE_CLAUSE || c.kind() == COMM_CLAUSE).collect();
                let Some(at) = cases.iter().position(|c| c.child_token(DEFAULT_KW).is_some()) else {
                    continue;
                };
                if at != 0 && at + 1 != cases.len() {
                    let keyword = cases[at].child_token(DEFAULT_KW).map(tx0_syntax::SyntaxToken::text_range);
                    let Some(range) = keyword else { continue };
                    cx.report_span(
                        tx0_diagnostics::Span::new(range.start, range.end),
                        crate::symbol(stmt),
                        "the `default` case is hidden between other cases",
                    )
                    .note("move it to the end or the start")
                    .emit();
                }
            }
        }
    }
}
