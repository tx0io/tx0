use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BLOCK_COMMENT, DECLARATION, EXPR_STMT, LINE_COMMENT, RETURN_STMT, TRANSLATION_UNIT};
use tx0_rule::{Context, Rule};

use super::info;

/// `// count = recount(list);`: code in a comment is not compiled, goes stale as the code
/// around it changes, and leaves a reader wondering whether it matters. Version control
/// keeps old code.
///
/// A comment counts when its text ends with `;` and reads as C statements on its own, an
/// assignment, a call, a declaration or a return.
pub(crate) struct CommentedOutCode(RuleInfo);

impl CommentedOutCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "commented-out-code",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a comment holds code that was switched off",
        ))
    }
}

impl Default for CommentedOutCode {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommentedOutCode {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let Some(unit) = cx.nodes_of(TRANSLATION_UNIT).next() else { return };
        let mut found = Vec::new();
        for token in unit.tokens() {
            for piece in token.leading_trivia() {
                if piece.kind() != LINE_COMMENT && piece.kind() != BLOCK_COMMENT {
                    continue;
                }
                let raw = piece.text();
                let raw = raw.strip_suffix(b"*/").unwrap_or(raw).trim_ascii_end();
                if !raw.ends_with(b";") {
                    continue;
                }
                let text = String::from_utf8_lossy(piece.text());
                let body = if piece.kind() == LINE_COMMENT {
                    text.strip_prefix("//").unwrap_or(&text).to_owned()
                } else if piece.kind() == BLOCK_COMMENT {
                    text.trim_start_matches("/*")
                        .trim_end_matches("*/")
                        .lines()
                        .map(|l| l.trim_start().trim_start_matches('*'))
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    continue;
                };
                if code(body.trim()) {
                    found.push((piece.text_range(), token));
                }
            }
        }
        for (range, token) in found {
            let symbol = crate::symbol(token.parent());
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                "this comment holds code",
            )
            .emit();
        }
    }
}

/// Whether text is C statements: it ends with `;` and parses as the body of a function
/// into expression statements, declarations or returns only, with at least one call,
/// assignment or return.
fn code(text: &str) -> bool {
    if !text.ends_with(';') || text.len() > 400 || !text.contains(['(', '=']) {
        return false;
    }
    let wrapped = format!("void f(void) {{\n{text}\n}}\n");
    let tree = tx0_cpp::parse(wrapped.as_bytes());
    if !tree.errors().is_empty() {
        return false;
    }
    let Some(body) = tree.root().descendants().find(|n| n.kind() == tx0_cpp::kind::COMPOUND_STMT) else {
        return false;
    };
    let statements: Vec<_> = body.children().collect();
    !statements.is_empty()
        && statements.iter().all(|s| [EXPR_STMT, DECLARATION, RETURN_STMT].contains(&s.kind()))
        && statements.iter().any(|s| {
            s.kind() == RETURN_STMT
                || s.descendants()
                    .any(|d| d.kind() == tx0_cpp::kind::CALL_EXPR || d.kind() == tx0_cpp::kind::ASSIGN_EXPR)
        })
        && !statements.iter().any(|s| {
            s.descendants()
                .any(|d| d.kind() == tx0_cpp::kind::MACRO_STMT || d.kind() == tx0_syntax::SyntaxKind::ERROR)
        })
        && !statements.iter().any(|s| {
            s.kind() == DECLARATION
                && s.descendants().any(|d| d.kind() == tx0_cpp::kind::TYPEDEF_NAME)
                && !s.descendants().any(|d| {
                    d.kind() == tx0_cpp::kind::INIT_DECLARATOR && d.child_token(tx0_cpp::kind::EQ).is_some()
                })
        })
}
