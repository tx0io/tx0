use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{BLOCK, CASE_CLAUSE, CASE_KW, IF_STMT, SWITCH_BODY};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{if_branches, jumps, keyword_span};

/// A `case` with statements that runs on into the next `case` because it ends without
/// `break`, `return`, `continue`, `throw` or `exit`: often a forgotten `break`. A comment
/// that says the fall-through is meant, or an empty `case` that shares the next one's
/// statements, is left alone.
pub(crate) struct SwitchFallthrough(RuleInfo);

impl SwitchFallthrough {
    pub(crate) fn new() -> Self {
        Self(info(
            "switch-fallthrough",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a case with statements falls through into the next case",
        ))
    }
}

/// Whether control cannot leave `stmt` at its end.
fn ends(stmt: SyntaxNode<'_>) -> bool {
    if jumps(stmt) {
        return true;
    }
    match stmt.kind() {
        BLOCK => stmt.children().last().is_some_and(ends),
        IF_STMT => {
            let (bodies, has_else) = if_branches(stmt);
            has_else && bodies.iter().all(|b| ends(*b))
        }
        _ => false,
    }
}

fn says_fallthrough(node: SyntaxNode<'_>) -> bool {
    node.first_token().is_some_and(|t| {
        t.leading_trivia().any(|p| {
            let text = String::from_utf8_lossy(p.text()).to_ascii_lowercase();
            text.contains("fall") || text.contains("no break") || text.contains("continue")
        })
    })
}

impl Rule for SwitchFallthrough {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for body in cx.nodes_of(SWITCH_BODY) {
            let clauses: Vec<_> = body.children().filter(|c| c.kind() == CASE_CLAUSE).collect();
            for pair in clauses.windows(2) {
                let (clause, next) = (pair[0], pair[1]);
                let skip = usize::from(clause.first_token().is_some_and(|t| t.kind() == CASE_KW));
                let stmts: Vec<_> = clause.children().skip(skip).collect();
                let Some(last) = stmts.last() else { continue };
                if ends(*last) || says_fallthrough(next) {
                    continue;
                }
                let symbol = crate::symbol(clause);
                cx.report_span(keyword_span(clause), symbol, "this case falls through into the next one")
                    .label(next, "the next case")
                    .note("end it with `break`, or say in a comment that the fall-through is meant")
                    .emit();
            }
        }
    }
}
