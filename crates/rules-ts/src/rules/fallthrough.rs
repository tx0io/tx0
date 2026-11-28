use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, SyntaxToken, TriviaClass};
use tx0_ts::kind::{CASE_CLAUSE, COLON, DEFAULT_CLAUSE, R_BRACE, SWITCH_STMT};

use super::info;
use crate::syntax::{completes, recovered, statements};

/// A `case` with statements that runs on into the next one, because it does not end with
/// `break`, `return`, `throw` or `continue`, is often missing its `break`.
///
/// A comment before the next case that says so, such as `// falls through` or
/// `// fallthrough`, marks it as meant. Empty cases that share the statements of the next,
/// as in `case 1: case 2:`, are not reported. Calls are assumed to return unless the
/// function is named for not returning, such as `throwError`, `assertNever` or
/// `process.exit`; a case that ends with a call to another function that always throws is
/// reported too, which is why this rule is recommended rather than on by default.
pub(crate) struct Fallthrough(RuleInfo);

impl Fallthrough {
    pub(crate) fn new() -> Self {
        Self(info(
            "fallthrough",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a case of a switch runs on into the next without a comment saying so",
        ))
    }
}

impl Default for Fallthrough {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Fallthrough {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for switch in cx.nodes_of(SWITCH_STMT) {
            let clauses: Vec<SyntaxNode<'_>> =
                switch.children().filter(|c| c.kind() == CASE_CLAUSE || c.kind() == DEFAULT_CLAUSE).collect();
            for pair in clauses.windows(2) {
                let (clause, next) = (pair[0], pair[1]);
                let body: Vec<SyntaxNode<'_>> = statements(clause).collect();
                let unsure = body.iter().any(|s| recovered(*s));
                if body.is_empty() || unsure || !body.iter().all(|s| completes(*s)) || marked(clause, next) {
                    continue;
                }
                let (Some(keyword), Some(colon)) = (next.first_token(), next.child_token(COLON)) else {
                    continue;
                };
                let span = Span::new(keyword.text_range().start, colon.text_range().end);
                let label = cx.text().get(span.start as usize..span.end as usize).unwrap_or("").to_owned();
                let label = label.split_whitespace().collect::<Vec<_>>().join(" ");
                cx.report_span(
                    span,
                    crate::symbol(next),
                    format!("the case before `{label}` runs on into it"),
                )
                .label(clause, "add `break`, or a comment that this is meant")
                .emit();
            }
        }
    }
}

/// Whether a comment between the end of a clause and the start of the next says that
/// falling through is meant. Comments before closing braces at the end of the clause
/// count, as in `{ ... // falls through }`.
fn marked(clause: SyntaxNode<'_>, next: SyntaxNode<'_>) -> bool {
    let closing =
        std::iter::successors(clause.last_token(), |t| t.prev_token()).take_while(|t| t.kind() == R_BRACE);
    let tokens = next.first_token().into_iter().chain(closing);
    tokens.flat_map(SyntaxToken::leading_trivia).filter(|p| p.class() == TriviaClass::Comment).any(
        |comment| {
            let text: String = String::from_utf8_lossy(comment.text())
                .to_ascii_lowercase()
                .chars()
                .filter(char::is_ascii_alphabetic)
                .collect();
            text.contains("fallthrough") || text.contains("fallsthrough")
        },
    )
}
