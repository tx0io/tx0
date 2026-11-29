use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

rule! {
    /// `$a = 1; $b = 2;` on one line: a second statement at the end of a line is easy to
    /// miss, and debuggers and coverage tools count both as one line. Templates that switch
    /// between HTML and PHP are left alone.
    MultipleStatementsPerLine,
    "multiple-statements-per-line",
    All,
    Note,
    ["style"],
    "two statements are written on one line",
}

/// Whether a statement is plain code, without HTML or PHP tags in or around it.
fn plain(stmt: SyntaxNode<'_>) -> bool {
    !matches!(stmt.kind(), INLINE_HTML_STMT | EMPTY_STMT | ECHO_STMT)
        && !stmt.tokens().any(|t| matches!(t.kind(), CLOSE_TAG | OPEN_TAG | INLINE_HTML))
}

fn check(cx: &mut Context<'_>) {
    let text = cx.text();
    let mut found = Vec::new();
    for block in cx.nodes_of(BLOCK).chain(cx.nodes_of(SOURCE_FILE)).chain(cx.nodes_of(NAMESPACE_BODY)) {
        let statements: Vec<_> = block.children().collect();
        for pair in statements.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let between =
                text.get(a.text_range().end as usize..b.text_range().start as usize).unwrap_or_default();
            if !between.contains('\n') && plain(a) && plain(b) {
                found.push(b);
            }
        }
    }
    for stmt in found {
        cx.report_span(
            crate::syntax::keyword_span(stmt),
            crate::symbol(stmt),
            "this statement shares a line with the one before",
        )
        .emit();
    }
}
