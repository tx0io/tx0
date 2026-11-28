use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_syntax::{TokenId, TriviaClass};

use super::info;

/// A comment that holds a whole statement, such as `-- DELETE FROM t WHERE x = 1;`, is code
/// kept around instead of removed; version control keeps old code. A comment counts when
/// its text parses as SQL that ends with `;` and starts with a statement keyword.
pub(crate) struct CommentedOutCode(RuleInfo);

impl CommentedOutCode {
    pub(crate) fn new() -> Self {
        Self(info(
            "commented-out-code",
            Tier::Strict,
            Level::Note,
            &["maintainability"],
            "a comment holds a statement that was commented out",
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
        let tree = cx.tree();
        let dialect = Dialect::of(tree);
        let count = u32::try_from(tree.tokens().len()).unwrap_or(u32::MAX);
        let mut found = Vec::new();
        for id in 0..count {
            for piece in tree.token(TokenId(id)).leading_trivia() {
                if piece.class() != TriviaClass::Comment {
                    continue;
                }
                let text = piece.text();
                let body = text.strip_prefix(b"--").unwrap_or(text).trim_ascii();
                if looks_like_statement(body, dialect) {
                    let range = piece.text_range();
                    found.push(Span::new(range.start, range.end));
                }
            }
        }
        for span in found {
            cx.report_span(
                span,
                String::new(),
                "this comment holds code; remove it and rely on version control",
            )
            .emit();
        }
    }
}

fn looks_like_statement(body: &[u8], dialect: Dialect) -> bool {
    const STARTS: &[&[u8]] = &[
        b"select ",
        b"insert ",
        b"update ",
        b"delete ",
        b"drop ",
        b"alter ",
        b"create ",
        b"exec ",
        b"truncate ",
    ];
    if !body.ends_with(b";") || body.len() < 12 || body.contains(&b'\n') {
        return false;
    }
    let lower = body.to_ascii_lowercase();
    if !STARTS.iter().any(|s| lower.starts_with(s)) {
        return false;
    }
    let tree = tx0_sql::parse(body, dialect);
    let statements: Vec<_> = tree.root().children().collect();
    tree.errors().is_empty()
        && statements.len() == 1
        && statements[0].kind() != tx0_sql::kind::GENERIC_STMT
        && !statements[0].descendants().any(|n| n.kind() == tx0_sql::kind::GENERIC_STMT)
}
