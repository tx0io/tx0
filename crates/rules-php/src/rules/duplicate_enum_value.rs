use tx0_php::kind::{CLASS_BODY, ENUM_CASE, ENUM_DECL, LITERAL};
use tx0_rule::Context;

rule! {
    /// `case Draft = 'd'; case Done = 'd';`: two cases of a backed enum with the same
    /// value are a compile error, and `from()` could not tell them apart anyway.
    DuplicateEnumValue,
    "duplicate-enum-value",
    Default,
    Error,
    ["bug"],
    "two cases of an enum have the same value",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for decl in cx.nodes_of(ENUM_DECL) {
        let Some(body) = decl.child(CLASS_BODY) else { continue };
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for case in body.children().filter(|c| c.kind() == ENUM_CASE) {
            let Some(value) = case.children().find(|c| c.kind() == LITERAL) else { continue };
            let text = value.text().to_vec();
            if seen.contains(&text) {
                found.push((value, String::from_utf8_lossy(&text).into_owned()));
            } else {
                seen.push(text);
            }
        }
    }
    for (value, text) in found {
        cx.report(value, format!("another case already has the value {text}")).emit();
    }
}
