use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::Element;
use tx0_ts::kind::{FOR_STMT, L_PAREN, R_PAREN, SEMICOLON};

use super::{info, shape};

/// `for (; ready(); ) { ... }` is a `while` loop in the clothes of a `for`: with neither an
/// initializer nor an update, the two semicolons only make the reader look for parts that
/// are not there.
///
/// Reported are `for` statements with a condition but no initializer and no update. A
/// `for (;;)` without condition is the usual way to write an endless loop and is left
/// alone. The fix, which is safe, writes `while (condition)`.
pub(crate) struct ForAsWhile(RuleInfo);

impl ForAsWhile {
    pub(crate) fn new() -> Self {
        Self(info(
            "for-as-while",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a for loop has a condition but neither initializer nor update",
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
        for statement in cx.nodes_of(FOR_STMT) {
            // The parts between `(` and `)`, by the semicolons that separate them.
            let mut parts: [Option<tx0_syntax::SyntaxNode<'_>>; 3] = [None, None, None];
            let mut slot = 0;
            let mut open = None;
            let mut close = None;
            for element in statement.elements() {
                match element {
                    Element::Token(t) if t.kind() == L_PAREN && open.is_none() => open = Some(t),
                    Element::Token(t) if t.kind() == SEMICOLON && close.is_none() => slot += 1,
                    Element::Token(t) if t.kind() == R_PAREN && close.is_none() => close = Some(t),
                    Element::Node(n) if close.is_none() && open.is_some() && slot < 3 => {
                        parts[slot] = Some(n);
                    }
                    _ => {}
                }
            }
            let (Some(_), Some(close), [None, Some(condition), None]) = (open, close, parts) else {
                continue;
            };
            if slot != 2 {
                continue;
            }
            let Some(keyword) = statement.first_token() else { continue };
            let start = keyword.text_range().start;
            let replacement = format!("while ({})", cx.text_of(condition));
            let edit = Edit { span: Span::new(start, close.text_range().end), replacement };
            cx.report_span(
                shape::span_of(keyword),
                crate::symbol(statement),
                "this `for` has only a condition; write `while`",
            )
            .fix(Applicability::Safe, "write `while`", vec![edit])
            .emit();
        }
    }
}
