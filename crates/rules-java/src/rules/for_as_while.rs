use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{FOR_INIT, FOR_STMT, FOR_UPDATE, R_PAREN};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::has_comment;

/// `for (; running; )` is a `while` loop written with the wrong keyword: it has a condition
/// and nothing else. The fix writes `while (running)`. A `for (;;)` without a condition is
/// a common way to write an endless loop and is left alone.
pub(crate) struct ForAsWhile(RuleInfo);

impl ForAsWhile {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-as-while",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `for` loop has only a condition, like a `while` loop",
        ))
    }
}

impl Default for ForAsWhile {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ForAsWhile {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            if stmt.child(FOR_INIT).is_some() || stmt.child(FOR_UPDATE).is_some() {
                continue;
            }
            let children: Vec<_> = stmt.children().collect();
            let [condition, _body] = children.as_slice() else { continue };
            let Some(close) = stmt.child_tokens().find(|t| t.kind() == R_PAREN) else { continue };
            found.push((stmt, *condition, close));
        }
        for (stmt, condition, close) in found {
            let text = cx.text_of(condition).to_owned();
            let span = Span::new(stmt.text_range().start, close.text_range().end);
            let edit = Edit { span, replacement: format!("while ({text})") };
            let head_comment = has_comment(stmt)
                && stmt.tokens().take_while(|t| t.id() != close.id()).skip(1).any(|t| {
                    t.leading_trivia().any(|p| matches!(p.class(), tx0_syntax::TriviaClass::Comment))
                });
            let Some(keyword) = stmt.first_token() else { continue };
            let range = keyword.text_range();
            let report = cx.report_span(
                Span::new(range.start, range.end),
                crate::symbol(stmt),
                "this `for` loop only has a condition",
            );
            if head_comment {
                report.emit();
            } else {
                report.fix(Applicability::Safe, "write a `while` loop", vec![edit]).emit();
            }
        }
    }
}
