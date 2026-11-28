use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::CAST_EXPR;
use tx0_rule::Context;

rule! {
    /// `(real) $x` and `(unset) $x`: PHP 8 removed both casts, and a file that uses them
    /// no longer compiles. `(real)` is `(float)` under its old name, which the fix writes;
    /// `(unset)` always gave `null`.
    RemovedCast,
    "removed-cast",
    Default,
    Error,
    ["bug"],
    "a cast is used that PHP 8 removed",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("(real") && !cx.text().contains("(unset") && !cx.text().contains("( ") {
        return;
    }
    let mut found = Vec::new();
    for cast in cx.nodes_of(CAST_EXPR) {
        let Some(token) = cast.first_token() else { continue };
        let word: String =
            String::from_utf8_lossy(token.text()).chars().filter(char::is_ascii_alphabetic).collect();
        let word = word.to_ascii_lowercase();
        if word == "real" || word == "unset" {
            let range = token.text_range();
            found.push((cast, Span::new(range.start, range.end), word));
        }
    }
    for (cast, span, word) in found {
        let report = cx.report(cast, format!("the `({word})` cast was removed in PHP 8.0"));
        if word == "real" {
            report
                .note("`(float)` is the same cast")
                .fix(
                    Applicability::Safe,
                    "use `(float)`",
                    vec![Edit { span, replacement: "(float)".to_owned() }],
                )
                .emit();
        } else {
            report.note("the cast always gave `null`; write `null`").emit();
        }
    }
}
