use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::TokenId;

rule! {
    /// `IF`, `Function`, `Return`: PHP reads keywords in any case, but the common coding
    /// standard writes them in lowercase, and mixed case makes code look inconsistent.
    /// `true`, `false` and `null` are left to the rule about literals. The fix writes the
    /// keyword in lowercase.
    KeywordCase,
    "keyword-case",
    Strict,
    Note,
    ["style"],
    "a keyword is not written in lowercase",
}

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut found = Vec::new();
    for id in tree.root().token_ids() {
        let token = tree.token(TokenId(id));
        let kind = token.kind();
        if !KEYWORDS.contains(kind) || matches!(kind, TRUE_KW | FALSE_KW | NULL_KW) {
            continue;
        }
        let text = token.text();
        if !text.iter().any(u8::is_ascii_uppercase) {
            continue;
        }
        // Keywords used as names of methods, constants and types keep their kind.
        if matches!(
            token.parent().kind(),
            NAME | NAME_EXPR | NAMED_TYPE | METHOD_CALL | STATIC_CALL | CLASS_CONST | NAMED_ARG
        ) {
            continue;
        }
        let r = token.text_range();
        found.push((Span::new(r.start, r.end), String::from_utf8_lossy(text).into_owned()));
    }
    for (span, text) in found {
        let lower = text.to_ascii_lowercase();
        cx.report_span(span, String::new(), format!("`{text}` is not written in lowercase"))
            .fix(
                Applicability::Safe,
                format!("write `{lower}`"),
                vec![Edit { span, replacement: lower.clone() }],
            )
            .emit();
    }
}
