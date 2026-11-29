//! An `@charset` that is not the first thing in the file. Browsers read it only as the
//! very first bytes; anywhere else it is ignored.

use tx0_css::kind::{AT_RULE, STYLESHEET};
use tx0_rule::Context;

use crate::syntax::at_rule_name;

declare!(
    LateCharset,
    "late-charset",
    Default,
    ["bug"],
    "an @charset is not at the start of the file and is ignored"
);

fn check(cx: &mut Context<'_>) {
    // Sass and Less move `@charset` to the start of the compiled file themselves.
    if crate::syntax::dialect(cx) != tx0_css::Dialect::CSS {
        return;
    }
    let Some(sheet) = cx.nodes_of(STYLESHEET).next() else { return };
    let found: Vec<_> = cx
        .nodes_of(AT_RULE)
        .filter(|r| at_rule_name(*r) == "charset")
        .filter(|r| {
            r.parent() != Some(sheet)
                || r.text_range().start != 0
                    && !cx
                        .text()
                        .get(..r.text_range().start as usize)
                        .unwrap_or_default()
                        .trim_start_matches('\u{feff}')
                        .is_empty()
        })
        .collect();
    for rule in found {
        cx.report(rule, "`@charset` is read only at the very start of the file").emit();
    }
}
