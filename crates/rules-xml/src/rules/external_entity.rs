//! A document type declaration that declares an external entity, with `SYSTEM` or
//! `PUBLIC`. Parsers that expand it read a file or URL into the document, the mechanism of
//! XML external entity attacks (CWE-611). Documentation builds include
//! shared parts this way on purpose, so the rule is strict.

use tx0_rule::Context;
use tx0_xml::kind::DOCTYPE;

declare!(
    ExternalEntity,
    "external-entity",
    Strict,
    ["security", "cwe-611"],
    "a document declares an external entity"
);

fn check(cx: &mut Context<'_>) {
    let tree = cx.tree();
    let mut found = Vec::new();
    for (i, token) in tree.tokens().iter().enumerate() {
        if token.kind != DOCTYPE {
            continue;
        }
        let token = tree.token(tx0_syntax::TokenId(u32::try_from(i).unwrap_or(0)));
        let text = String::from_utf8_lossy(token.text()).into_owned();
        for (at, _) in text.match_indices("<!ENTITY") {
            let decl = &text[at..text[at..].find('>').map_or(text.len(), |e| at + e)];
            if decl.contains(" SYSTEM ") || decl.contains(" PUBLIC ") {
                let start = token.text_range().start + u32::try_from(at).unwrap_or(0);
                found.push(tx0_diagnostics::Span::new(start, start + u32::try_from(decl.len()).unwrap_or(0)));
            }
        }
    }
    for span in found {
        cx.report_span(span, String::new(), "the entity reads an external file or URL when expanded").emit();
    }
}
