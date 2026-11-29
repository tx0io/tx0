use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// `} else if (...) {`: PHP reads this as an `if` nested in an `else`, and the common
    /// coding standard writes `elseif`, which is one clause and the only form that works
    /// in the alternative syntax. The fix joins the words.
    ElseIfSpacing,
    "else-if-spacing",
    All,
    Note,
    ["style"],
    "`else if` is written as two words",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("else if") {
        return;
    }
    let mut found = Vec::new();
    for clause in cx.nodes_of(ELSE_CLAUSE) {
        let Some(inner) = clause.first_child().filter(|c| c.kind() == IF_STMT) else { continue };
        let (Some(else_kw), Some(if_kw)) = (clause.first_token(), inner.first_token()) else { continue };
        if else_kw.kind() != ELSE_KW || if_kw.kind() != IF_KW {
            continue;
        }
        let Some(between) =
            cx.text().get(else_kw.text_range().end as usize..if_kw.text_range().start as usize)
        else {
            continue;
        };
        if between.chars().all(|c| c == ' ') {
            found.push((clause, Span::new(else_kw.text_range().start, if_kw.text_range().end)));
        }
    }
    for (clause, span) in found {
        cx.report_span(span, crate::symbol(clause), "`else if` is written as two words")
            .fix(Applicability::Safe, "write `elseif`", vec![Edit { span, replacement: "elseif".to_owned() }])
            .emit();
    }
}
