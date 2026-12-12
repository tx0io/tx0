//! A zero length with a unit, as `0px`. Zero is zero in every unit; the unit adds nothing.
//! Zeros inside functions such as `calc()`, which need the unit, are left alone, and so are
//! custom properties (`--inset: 0px`): their value is used as written, and inside `calc()`
//! a zero without a unit is not a length. So are properties where a zero without a unit
//! means something else: in `flex` it is a flex factor, so `flex: 1 0px` and `flex: 1 0`
//! differ, and `flex-basis`, `columns`, `font` and `border-image` mix lengths with numbers
//! in the same way or did in browsers still in use. The fix removes the unit.

use tx0_css::kind::{DIMENSION, VALUE};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

use crate::data::{LENGTH_UNITS, listed};
use crate::syntax::{Decl, number};

declare!(ZeroWithUnit, "zero-with-unit", Strict, ["style"], "a zero length has a unit");

/// Properties where a zero keeps its unit (see the module).
const UNIT_NEEDED: [&str; 5] = ["flex", "flex-basis", "box-flex", "columns", "font"];

fn check(cx: &mut Context<'_>) {
    let values: Vec<_> = cx.nodes_of(VALUE).collect();
    let mut found = Vec::new();
    for value in values {
        let keeps_unit = value.parent().and_then(Decl::of).is_some_and(|d| {
            let name = d.name().to_ascii_lowercase();
            let name = name.strip_prefix("-webkit-").or_else(|| name.strip_prefix("-ms-")).unwrap_or(&name);
            name.starts_with("--") || UNIT_NEEDED.contains(&name) || name.starts_with("border-image")
        });
        if keeps_unit {
            continue;
        }
        for token in value.child_tokens().filter(|t| t.kind() == DIMENSION) {
            let Some((n, unit)) = number(token) else { continue };
            if n == 0.0 && listed(LENGTH_UNITS, &unit) {
                found.push((token, unit, value));
            }
        }
    }
    for (token, unit, value) in found {
        let range = token.text_range();
        let digits = range.end - u32::try_from(unit.len()).unwrap_or(0);
        cx.report_span(
            Span::new(range.start, range.end),
            crate::symbol(value),
            format!("a zero length needs no `{unit}`"),
        )
        .fix(
            Applicability::Safe,
            "remove the unit",
            vec![Edit { span: Span::new(digits, range.end), replacement: String::new() }],
        )
        .emit();
    }
}
