use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{EXPR_LIST, RANGE_CLAUSE, RANGE_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;

/// `for i, _ := range xs` says the same as `for i := range xs`, and `for _ = range xs` the
/// same as `for range xs`. The blank identifier there only adds noise.
///
/// Reported are range clauses whose last variable is `_`, with `:=` or `=`. The fix
/// removes the blank variable, and with it the assignment when nothing is left, and is
/// safe.
pub(crate) struct BlankRangeVariable(RuleInfo);

impl BlankRangeVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "blank-range-variable",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `range` clause names a blank variable that can be left out",
        ))
    }
}

impl Default for BlankRangeVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BlankRangeVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RANGE_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(RANGE_CLAUSE) {
            let Some(vars) = clause.child(EXPR_LIST) else { continue };
            let names: Vec<_> = vars.children().collect();
            let Some(last) = names.last().filter(|n| n.text() == b"_") else { continue };
            let Some(range_kw) = clause.child_token(RANGE_KW) else { continue };
            let (span, rewritten) = if names.len() == 1 {
                // `_ = range xs` or `_ := range xs`: drop everything before `range`.
                (Span::new(clause.text_range().start, range_kw.text_range().start), String::new())
            } else {
                // `i, _ := range xs`: drop `, _`.
                let previous = names[names.len() - 2];
                (Span::new(previous.text_range().end, last.text_range().end), String::new())
            };
            cx.report(*last, "the blank variable of this `range` can be left out")
                .fix(
                    Applicability::Safe,
                    "leave out the blank variable",
                    vec![Edit { span, replacement: rewritten }],
                )
                .emit();
        }
    }
}
