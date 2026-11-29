use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::{SyntaxNode, SyntaxToken};
use tx0_ts::kind::{
    ARG_LIST, CALL_EXPR, INDEX_EXPR, L_BRACK, L_PAREN, QUESTION_DOT, TAGGED_TEMPLATE_EXPR, TEMPLATE_EXPR,
    TYPE_ARGS,
};

use super::info;
use crate::syntax::{recovered, token_span};

/// ```text
/// const total = base
/// (items || []).forEach(add)
/// ```
///
/// A line that starts with `(`, `[` or a template literal continues the expression on the
/// line before when that line has no semicolon: the code above calls `base` with
/// `items || []`. Automatic semicolon insertion does not apply there, so what reads as two
/// statements is one.
///
/// A call, element access or tagged template is reported when its `(`, `[` or template
/// starts a new line, right after the end of the expression it applies to, and that line
/// is indented no deeper than the line where the expression starts. A deeper indent shows
/// that the continuation is meant, as in a chain of calls split over lines. Files with
/// syntax errors are skipped.
pub(crate) struct UnexpectedMultiline(RuleInfo);

impl UnexpectedMultiline {
    pub(crate) fn new() -> Self {
        Self(info(
            "unexpected-multiline",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a line starting with `(`, `[` or a template continues the expression above",
        ))
    }
}

impl Default for UnexpectedMultiline {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnexpectedMultiline {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.tree().errors().is_empty() {
            return;
        }
        for (kind, what) in [
            (CALL_EXPR, "is called"),
            (INDEX_EXPR, "is indexed"),
            (TAGGED_TEMPLATE_EXPR, "tags the template"),
        ] {
            for expr in cx.nodes_of(kind) {
                // The opener is the token after the target, and it must start a line: most
                // are on the line of the target, which is the cheapest thing to look at.
                let next =
                    expr.first_child().and_then(SyntaxNode::last_token).and_then(SyntaxToken::next_token);
                if !next.is_some_and(|t| t.leading_trivia().any(|piece| piece.text().contains(&b'\n'))) {
                    continue;
                }
                let Some(opener) = opener(expr) else { continue };
                if !starts_line(cx.text(), opener) || indented(cx.text(), expr, opener) || recovered(expr) {
                    continue;
                }
                cx.report_span(
                    token_span(opener),
                    crate::symbol(expr),
                    format!("the expression on the line above {what} by this line"),
                )
                .note("end the line above with a semicolon if two statements are meant")
                .emit();
            }
        }
    }
}

/// The token that starts the arguments, index or template, if nothing such as `?.` or type
/// arguments comes between it and the expression it applies to.
fn opener(expr: SyntaxNode<'_>) -> Option<SyntaxToken<'_>> {
    let target = expr.first_child()?;
    let next = target.last_token()?.next_token()?;
    let expected = match expr.kind() {
        k if k == CALL_EXPR => expr.child(ARG_LIST)?.first_token().filter(|t| t.kind() == L_PAREN)?,
        k if k == INDEX_EXPR => expr.child_token(L_BRACK)?,
        _ => expr.child(TEMPLATE_EXPR)?.first_token()?,
    };
    if expr.child_token(QUESTION_DOT).is_some() || expr.child(TYPE_ARGS).is_some() {
        return None;
    }
    (next == expected).then_some(expected)
}

/// Whether only whitespace and comments come between the start of a token's line and the
/// token, with a line break in its leading trivia.
fn starts_line(text: &str, token: SyntaxToken<'_>) -> bool {
    // The line break is looked for first: without one, the start of the line can be far
    // back on a long line of minified code.
    if !token.leading_trivia().any(|piece| piece.text().contains(&b'\n')) {
        return false;
    }
    let start = token.text_range().start as usize;
    let before = &text.as_bytes()[..start];
    let line_start = before.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    before[line_start..].iter().all(u8::is_ascii_whitespace)
}

/// Whether the line of `opener` is indented deeper than the line where `expr` starts.
fn indented(text: &str, expr: SyntaxNode<'_>, opener: SyntaxToken<'_>) -> bool {
    indent(text, opener.text_range().start as usize) > indent(text, expr.text_range().start as usize)
}

/// The number of spaces and tabs at the start of the line containing `offset`.
fn indent(text: &str, offset: usize) -> usize {
    let bytes = text.as_bytes();
    let start = bytes[..offset].iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    bytes[start..].iter().take_while(|b| **b == b' ' || **b == b'\t').count()
}
