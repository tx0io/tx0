use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::{CASE_CLAUSE, SEMICOLON};
use tx0_rule::Context;

rule! {
    /// `case 1;` instead of `case 1:`: PHP accepts a semicolon after a case label, but it
    /// reads like the end of a statement, and PHP 8.5 deprecates it. The fix writes a
    /// colon.
    CaseTerminatedBySemicolon,
    "case-terminated-by-semicolon",
    Recommended,
    Warning,
    ["maintainability"],
    "a `case` label ends with a semicolon",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for clause in cx.nodes_of(CASE_CLAUSE) {
        if let Some(semicolon) = clause.child_tokens().find(|t| t.kind() == SEMICOLON) {
            let r = semicolon.text_range();
            found.push((clause, Span::new(r.start, r.end)));
        }
    }
    for (clause, span) in found {
        let at = crate::syntax::keyword_span(clause);
        cx.report_span(Span::new(at.start, span.end), crate::symbol(clause), "this case label ends with `;`")
            .note("a semicolon after a case label is deprecated since PHP 8.5")
            .fix(Applicability::Safe, "use `:`", vec![Edit { span, replacement: ":".to_owned() }])
            .emit();
    }
}
