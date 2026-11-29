//! A declaration whose value runs into the next line's declaration because a `;` is
//! missing, as `color: red` followed by `margin: 0`. CSS reads both as one invalid value
//! and drops it.

use tx0_css::kind::{COLON, DECLARATION, IDENT};
use tx0_rule::Context;

use crate::data::{PROPERTIES, listed};
use crate::syntax::Decl;

declare!(
    MissingSemicolon,
    "missing-semicolon",
    Default,
    ["bug"],
    "a declaration runs into the next because a semicolon is missing"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for decl in cx.nodes_of(DECLARATION).filter_map(Decl::of) {
        let name = decl.name();
        if name.starts_with("--") || name == "filter" || name == "-ms-filter" {
            continue;
        }
        let Some(value) = decl.value else { continue };
        let tokens: Vec<_> = value.child_tokens().collect();
        for pair in tokens.windows(2) {
            let (name, colon) = (pair[0], pair[1]);
            let newline = name.leading_trivia().any(|p| p.text().contains(&b'\n'));
            if name.kind() == IDENT && colon.kind() == COLON && newline {
                let word = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
                if listed(PROPERTIES, &word) || crate::data::unprefixed(&word).1 {
                    found.push((decl.node, word));
                }
            }
        }
    }
    for (node, word) in found {
        cx.report(node, format!("a `;` is missing before `{word}`; both declarations are dropped")).emit();
    }
}
