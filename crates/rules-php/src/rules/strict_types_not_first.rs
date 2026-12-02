use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// `declare(strict_types=1);` after other statements: PHP accepts the directive only as
    /// the very first statement of a file and stops with a compile error otherwise.
    StrictTypesNotFirst,
    "strict-types-not-first",
    Default,
    Error,
    ["bug"],
    "`declare(strict_types=1)` is not the first statement",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("strict_types") {
        return;
    }
    let mut found = Vec::new();
    for root in cx.nodes_of(SOURCE_FILE) {
        let mut seen_code = false;
        for stmt in root.children() {
            let strict = stmt.kind() == DECLARE_STMT
                && stmt.children().any(|i| {
                    i.kind() == DECLARE_ITEM
                        && i.first_token().is_some_and(|t| t.text().eq_ignore_ascii_case(b"strict_types"))
                });
            if strict && seen_code {
                found.push(stmt);
            }
            let blank_html = stmt.kind() == INLINE_HTML_STMT
                && stmt
                    .first_token()
                    .is_some_and(|t| {
                        t.kind() == OPEN_TAG
                            || t.text().iter().all(u8::is_ascii_whitespace)
                            // `#!/usr/bin/env php` on the first line, which PHP skips.
                            || (!seen_code && t.text().starts_with(b"#!") && !t.text().trim_ascii_end().contains(&b'\n'))
                    });
            if !strict && !blank_html && stmt.kind() != EMPTY_STMT {
                seen_code = true;
            }
        }
    }
    for stmt in found {
        cx.report_span(
            crate::syntax::keyword_span(stmt),
            crate::symbol(stmt),
            "`strict_types` must be declared before any other statement",
        )
        .emit();
    }
}
