//! A number with a unit that CSS does not define, such as `10pxx` or `2sec`. The browser
//! drops the declaration.

use tx0_css::kind::{DIMENSION, VALUE};
use tx0_rule::Context;

use crate::data::{UNITS, listed};
use crate::syntax::number;

declare!(UnknownUnit, "unknown-unit", Default, ["bug"], "a value uses a unit that does not exist");

fn check(cx: &mut Context<'_>) {
    let preprocessed = crate::syntax::dialect(cx) != tx0_css::Dialect::CSS;
    let values: Vec<_> = cx.nodes_of(VALUE).collect();
    let mut found = Vec::new();
    for value in values {
        for token in value.tokens().filter(|t| t.kind() == DIMENSION) {
            let Some((_, unit)) = number(token) else { continue };
            if unit.contains('\\') || unit.starts_with('-') || listed(UNITS, &unit) {
                continue;
            }
            // Keys of SCSS and Less maps, such as `(2xl: 1536px)`, are not lengths.
            let parent = value.token_parent(token.id()).unwrap_or(value);
            if preprocessed
                && parent.ancestors().take_while(|a| *a != value).any(|a| a.kind() == tx0_css::kind::PARENS)
            {
                continue;
            }
            if preprocessed && parent.kind() == tx0_css::kind::PARENS {
                continue;
            }
            found.push((parent, unit));
        }
    }
    for (node, unit) in found {
        cx.report(node, format!("`{unit}` is not a CSS unit")).emit();
    }
}
