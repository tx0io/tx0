//! A boolean attribute set to `"false"`, such as `disabled="false"`. Boolean attributes
//! are on whenever they are present, whatever their value, so the control is disabled.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    FalseBooleanAttribute,
    "false-boolean-attribute",
    Default,
    ["bug"],
    "a boolean attribute set to false is still on"
);

const BOOLEAN: &[&str] = &[
    "allowfullscreen",
    "async",
    "autofocus",
    "autoplay",
    "checked",
    "controls",
    "default",
    "defer",
    "disabled",
    "formnovalidate",
    "inert",
    "ismap",
    "itemscope",
    "loop",
    "multiple",
    "muted",
    "nomodule",
    "novalidate",
    "open",
    "playsinline",
    "readonly",
    "required",
    "reversed",
    "selected",
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.foreign
            || element.name.contains('-')
            || !tx0_html::HTML_ELEMENTS.contains(&element.name.as_str())
        {
            continue;
        }
        for attr in &element.attrs {
            if !BOOLEAN.contains(&attr.name.as_str()) {
                continue;
            }
            if attr.literal().is_some_and(|v| v.trim().eq_ignore_ascii_case("false")) {
                cx.report(
                    doc.attr_node(attr),
                    format!(
                        "`{}=\"false\"` still turns `{}` on; leave the attribute out",
                        attr.raw_name, attr.raw_name
                    ),
                )
                .emit();
            }
        }
    }
}
