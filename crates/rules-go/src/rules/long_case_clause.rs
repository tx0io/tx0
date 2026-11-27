use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_go::kind::{CASE_CLAUSE, COLON, COMM_CLAUSE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{code_lines, statements};

/// A case of a `switch` or `select` whose body runs over many lines buries the structure
/// of the switch: the cases are hard to compare, and the next case is far away. Moving the
/// body into a function gives it a name and keeps the switch readable.
///
/// The length is counted in lines of code of the statements after the colon, as for
/// function length: lines with at least one token. The maximum is the parameter
/// `max_lines`, 30 by default.
pub(crate) struct LongCaseClause(RuleInfo);

impl LongCaseClause {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "long-case-clause",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a case of a switch has more lines of code than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_lines".to_owned(),
            default: ParamValue::Integer(30),
            description: "the most lines of code the body of one case may have".to_owned(),
        }];
        Self(info)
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
        let max = usize::try_from(cx.integer("max_lines")).unwrap_or(usize::MAX);
        let text = cx.text();
        let mut clauses: Vec<_> = cx.nodes_of(CASE_CLAUSE).collect();
        clauses.extend(cx.nodes_of(COMM_CLAUSE));
        clauses.sort_by_key(|c| c.text_range().start);
        for clause in clauses {
            let body = statements(clause);
            let lines: usize = body.iter().map(|s| code_lines(text, *s)).sum();
            if lines <= max {
                continue;
            }
            let Some(colon) = clause.child_token(COLON) else { continue };
            let start = clause.text_range().start;
            let symbol = crate::symbol(clause);
            cx.report_span(
                Span::new(start, colon.text_range().end),
                symbol,
                format!("this case has {lines} lines of code, more than {max}"),
            )
            .note("move the body into a function")
            .emit();
        }
    }
}
