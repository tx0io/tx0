use tx0_diagnostics::Applicability;
use tx0_php::kind::*;
use tx0_rule::{Context, replace};

rule! {
    /// `foo();;` or a `;` on a line of its own: an empty statement does nothing and is
    /// usually left over from an edit. Bodies of loops and conditions that are only `;`
    /// are reported by the rule about stray semicolons. The fix removes it.
    EmptyStatement,
    "empty-statement",
    Strict,
    Note,
    ["style"],
    "a statement is empty",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains(';') {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(EMPTY_STMT)
        .filter(|s| s.first_token().is_some_and(|t| t.kind() == SEMICOLON))
        .filter(|s| {
            s.parent().is_some_and(|p| matches!(p.kind(), BLOCK | SOURCE_FILE | NAMESPACE_BODY | CASE_CLAUSE))
        })
        .collect();
    for stmt in found {
        cx.report(stmt, "this statement is empty")
            .fix(Applicability::Safe, "remove it", vec![replace(stmt, "")])
            .emit();
    }
}
