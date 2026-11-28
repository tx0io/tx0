use tx0_diagnostics::Applicability;
use tx0_php::kind::{LITERAL, STRING};
use tx0_rule::{Context, replace};

rule! {
    /// `"Saved"` in double quotes without a variable or escape: single quotes say that
    /// nothing in the string is interpreted, so a later `$` or `\n` added to it does not
    /// change meaning by accident. The fix writes single quotes.
    DoubleQuotesWithoutInterpolation,
    "double-quotes-without-interpolation",
    Strict,
    Note,
    ["style"],
    "a string in double quotes has nothing to interpolate",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains('"') {
        return;
    }
    let mut found = Vec::new();
    for literal in cx.nodes_of(LITERAL) {
        let Some(token) = literal.first_token().filter(|t| t.kind() == STRING) else { continue };
        let text = token.text();
        if text.first() != Some(&b'"') {
            continue;
        }
        let body = &text[1..text.len().saturating_sub(1)];
        if body.iter().any(|b| matches!(b, b'\\' | b'$' | b'\'' | b'\n')) {
            continue;
        }
        found.push((literal, format!("'{}'", String::from_utf8_lossy(body))));
    }
    for (literal, rewrite) in found {
        cx.report(literal, "this string has nothing to interpolate")
            .fix(Applicability::Safe, "use single quotes", vec![replace(literal, rewrite)])
            .emit();
    }
}
