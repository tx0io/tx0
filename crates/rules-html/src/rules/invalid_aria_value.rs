//! An ARIA state or property set to a value it does not take, such as
//! `aria-hidden="yes"` or `aria-live="loud"`. Browsers treat it as not set.

use tx0_rule::Context;

use super::aria::VALUES;
use crate::doc::Doc;

declare!(
    InvalidAriaValue,
    "invalid-aria-value",
    Default,
    ["bug", "accessibility"],
    "an aria attribute has a value it does not accept"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for attr in &element.attrs {
            let Some(rest) = attr.name.strip_prefix("aria-") else { continue };
            let Some((_, allowed)) = VALUES.iter().find(|(n, _)| *n == rest) else { continue };
            let Some(value) = attr.decoded() else { continue };
            let value = value.trim().to_ascii_lowercase();
            if value.is_empty() || allowed.contains(&value.as_str()) {
                continue;
            }
            let options = allowed.iter().map(|a| format!("`{a}`")).collect::<Vec<_>>().join(", ");
            cx.report(doc.attr_node(attr), format!("`{}` takes {options}, not `{value}`", attr.raw_name))
                .emit();
        }
    }
}
