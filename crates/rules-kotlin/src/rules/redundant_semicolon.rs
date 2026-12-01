use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_diagnostics::Edit;
use tx0_diagnostics::Span;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxKind;

use super::info;

/// In Kotlin, a line break ends a statement, so `;` at the end of a line is noise. Semicolons
/// that separate statements on one line, and the one after the entries of an enum class with
/// members, are needed and left alone.
pub(crate) struct RedundantSemicolon(RuleInfo);

impl RedundantSemicolon {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-semicolon",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `;` ends a statement that a line break ends anyway",
        ))
    }
}

impl Default for RedundantSemicolon {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantSemicolon {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [BLOCK, LAMBDA_EXPR, SOURCE_FILE, CLASS_BODY] {
            for node in cx.nodes_of(kind) {
                if kind == CLASS_BODY && node.child(ENUM_ENTRY).is_some() {
                    continue;
                }
                for token in node.child_tokens().filter(|t| t.kind() == SEMICOLON) {
                    let Some(next) = token.next_token() else { continue };
                    let line_ends = next.leading_trivia().any(|p| p.text().contains(&b'\n'))
                        || matches!(next.kind(), R_BRACE | SEMICOLON | SyntaxKind::EOF);
                    if !line_ends || empty_body(token) {
                        continue;
                    }
                    let range = token.text_range();
                    cx.report_span(
                        Span::new(range.start, range.end),
                        crate::symbol(node),
                        "the `;` is not needed",
                    )
                    .fix(
                        Applicability::Safe,
                        "remove it",
                        vec![Edit { span: Span::new(range.start, range.end), replacement: String::new() }],
                    )
                    .emit();
                }
            }
        }
    }
}

/// `while (f());`: the `;` is the empty body of a loop or an `if`; removing it makes the next
/// statement the body.
fn empty_body(semicolon: tx0_syntax::SyntaxToken<'_>) -> bool {
    let Some(prev) = semicolon.prev_token() else { return false };
    if !matches!(prev.kind(), R_PAREN | ELSE_KW | DO_KW) {
        return false;
    }
    // the `)` of the header (or `else`, `do`) itself, not the `)` of a call in the body
    let owner = prev.parent();
    matches!(owner.kind(), WHILE_STMT | FOR_STMT | IF_EXPR | DO_WHILE_STMT)
        && owner.last_token().is_some_and(|t| t.text_range() == prev.text_range())
}
