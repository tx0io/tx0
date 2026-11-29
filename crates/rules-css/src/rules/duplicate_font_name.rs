//! A font family list that names the same font twice, as `Arial, Helvetica, Arial`.

use tx0_css::kind::DECLARATION;
use tx0_rule::Context;

use crate::syntax::{Decl, dialect};

declare!(
    DuplicateFontName,
    "duplicate-font-name",
    Recommended,
    ["smell"],
    "a font family list names a font twice"
);

/// The family names of a `font-family` value, lowercase and without quotes.
pub(crate) fn families(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(|f| f.trim().trim_matches(['"', '\'']).to_ascii_lowercase())
        .filter(|f| !f.is_empty())
        .collect()
}

fn check(cx: &mut Context<'_>) {
    let dialect = dialect(cx);
    let decls: Vec<_> =
        cx.nodes_of(DECLARATION).filter_map(Decl::of).filter(|d| d.name() == "font-family").collect();
    for decl in decls {
        if decl.dynamic(dialect) {
            continue;
        }
        let names = families(&decl.value_text());
        if let Some((_, name)) = names.iter().enumerate().find(|(i, n)| names[..*i].contains(n)) {
            cx.report(decl.node, format!("the font `{name}` is listed twice")).emit();
        }
    }
}
