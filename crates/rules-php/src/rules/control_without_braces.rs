use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

rule! {
    /// `if ($ok) return;` without braces: a second line added under it looks guarded but
    /// is not. Bodies in braces, or in the alternative syntax of templates, cannot be
    /// misread. `else if` is left to the rule about it.
    ControlWithoutBraces,
    "control-without-braces",
    Strict,
    Note,
    ["style"],
    "the body of a control structure is not in braces",
}

fn braced(body: SyntaxNode<'_>) -> bool {
    matches!(body.kind(), BLOCK | COLON_BLOCK)
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for stmt in cx.nodes_of(IF_STMT).chain(cx.nodes_of(ELSEIF_CLAUSE)) {
        if let Some(body) =
            stmt.children().nth(1).filter(|b| !matches!(b.kind(), ELSEIF_CLAUSE | ELSE_CLAUSE))
            && !braced(body)
        {
            found.push(stmt);
        }
    }
    for clause in cx.nodes_of(ELSE_CLAUSE) {
        if let Some(body) = clause.first_child()
            && !braced(body)
            && body.kind() != IF_STMT
        {
            found.push(clause);
        }
    }
    for stmt in cx.nodes_of(WHILE_STMT).chain(cx.nodes_of(FOR_STMT)).chain(cx.nodes_of(FOREACH_STMT)) {
        if let Some(body) = super::loops::body(stmt)
            && !braced(body)
            && body.kind() != EMPTY_STMT
        {
            found.push(stmt);
        }
    }
    found.sort_by_key(|n| n.text_range().start);
    for stmt in found {
        cx.report_span(crate::syntax::keyword_span(stmt), crate::symbol(stmt), "this body is not in braces")
            .emit();
    }
}
