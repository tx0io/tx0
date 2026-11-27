use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{BLOCK, CLASS_BODY, EMPTY_STMT, ENUM_BODY, SEMICOLON, SOURCE_FILE, SWITCH_GROUP};
use tx0_rule::{Context, Rule};

use super::info;

/// A `;` on its own among statements or members, as in `return x;;` or after a method's
/// closing brace, does nothing. The fix removes it.
///
/// The `;` that ends the constants of an enum is part of its syntax and is left alone, and
/// so is an empty statement as the body of a loop or `if`, which other rules look at.
pub(crate) struct StraySemicolon(RuleInfo);

impl StraySemicolon {
    pub(crate) fn new() -> Self {
        Self(info(
            "stray-semicolon",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a semicolon stands alone where it does nothing",
        ))
    }
}

impl Default for StraySemicolon {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StraySemicolon {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut spans = Vec::new();
        for stmt in cx.nodes_of(EMPTY_STMT) {
            if stmt.parent().is_some_and(|p| p.kind() == BLOCK || p.kind() == SWITCH_GROUP) {
                let range = stmt.text_range();
                spans.push((Span::new(range.start, range.end), crate::symbol(stmt)));
            }
        }
        for kind in [CLASS_BODY, SOURCE_FILE] {
            for body in cx.nodes_of(kind) {
                for token in body.child_tokens().filter(|t| t.kind() == SEMICOLON) {
                    let range = token.text_range();
                    spans.push((Span::new(range.start, range.end), crate::symbol(body)));
                }
            }
        }
        // In an enum body, every `;` after the first one, which ends the constants.
        for body in cx.nodes_of(ENUM_BODY) {
            for token in body.child_tokens().filter(|t| t.kind() == SEMICOLON).skip(1) {
                let range = token.text_range();
                spans.push((Span::new(range.start, range.end), crate::symbol(body)));
            }
        }
        spans.sort_by_key(|(s, _)| s.start);
        for (span, symbol) in spans {
            let edit = Edit { span, replacement: String::new() };
            cx.report_span(span, symbol, "this semicolon does nothing")
                .fix(Applicability::Safe, "remove the semicolon", vec![edit])
                .emit();
        }
    }
}
