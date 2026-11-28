//! An `aria-` attribute that WAI-ARIA does not define, usually a misspelling such as
//! `aria-labeledby` or `aria-role`. Browsers ignore it, so the state or name it was meant
//! to give is missing.

use tx0_rule::Context;

use super::aria::{ATTRIBUTES, listed};
use crate::doc::Doc;

declare!(
    UnknownAriaAttribute,
    "unknown-aria-attribute",
    Default,
    ["bug", "accessibility"],
    "an aria attribute does not exist"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        for attr in &element.attrs {
            let Some(rest) = attr.name.strip_prefix("aria-") else { continue };
            if listed(ATTRIBUTES, rest) || rest.contains(['{', '}', '$', '[', '(', '%']) {
                continue;
            }
            let hint = match rest {
                "labeledby" => "; the attribute is `aria-labelledby`",
                "role" => "; the role goes in `role`",
                _ => "",
            };
            cx.report(doc.attr_node(attr), format!("`{}` is not an ARIA attribute{hint}", attr.raw_name))
                .emit();
        }
    }
}
