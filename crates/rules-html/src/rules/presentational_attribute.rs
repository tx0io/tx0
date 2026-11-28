//! An attribute that sets presentation, which the HTML standard made obsolete in favor of
//! CSS: `align`, `bgcolor`, `border` on images, `cellpadding`, `valign`, `width` on table
//! cells, and the like. Browsers still apply most of them, but they override styles in
//! surprising ways and keep the look of a page spread through its markup.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    PresentationalAttribute,
    "presentational-attribute",
    Recommended,
    ["maintainability"],
    "an element uses an obsolete presentational attribute"
);

/// Obsolete presentational attributes and the elements they are obsolete on; an empty
/// list means all elements.
const OBSOLETE: &[(&str, &[&str])] = &[
    (
        "align",
        &[
            "caption", "col", "colgroup", "div", "h1", "h2", "h3", "h4", "h5", "h6", "hr", "iframe", "img",
            "input", "legend", "object", "p", "table", "tbody", "td", "tfoot", "th", "thead", "tr", "embed",
            "section", "header", "footer", "span",
        ],
    ),
    ("alink", &["body"]),
    ("background", &["body", "table", "td", "th", "thead", "tbody", "tfoot", "tr"]),
    ("bgcolor", &["body", "table", "td", "th", "tr", "thead", "tbody", "tfoot"]),
    ("border", &["img", "object", "iframe", "input"]),
    ("cellpadding", &["table"]),
    ("cellspacing", &["table"]),
    ("char", &["col", "colgroup", "tbody", "td", "tfoot", "th", "thead", "tr"]),
    ("charoff", &["col", "colgroup", "tbody", "td", "tfoot", "th", "thead", "tr"]),
    ("clear", &["br"]),
    ("color", &["font", "hr"]),
    ("compact", &["dl", "menu", "ol", "ul"]),
    ("frame", &["table"]),
    ("frameborder", &["iframe"]),
    ("height", &["table", "td", "th", "tr"]),
    ("hspace", &["embed", "iframe", "img", "input", "object"]),
    ("link", &["body"]),
    ("marginheight", &["body", "iframe"]),
    ("marginwidth", &["body", "iframe"]),
    ("noshade", &["hr"]),
    ("nowrap", &["td", "th"]),
    ("rules", &["table"]),
    ("scrolling", &["iframe"]),
    ("size", &["hr"]),
    ("text", &["body"]),
    ("valign", &["col", "colgroup", "tbody", "td", "tfoot", "th", "thead", "tr"]),
    ("vlink", &["body"]),
    ("vspace", &["embed", "iframe", "img", "input", "object"]),
    ("width", &["col", "colgroup", "hr", "pre", "table", "td", "th"]),
];

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if element.foreign || element.name.contains('-') {
            continue;
        }
        for attr in &element.attrs {
            let Some((_, on)) = OBSOLETE.iter().find(|(n, _)| *n == attr.name) else { continue };
            if !on.contains(&element.name.as_str()) {
                continue;
            }
            let tag = doc.written_name(element);
            cx.report(doc.attr_node(attr), format!("`{}` on a `{tag}` is obsolete; use CSS", attr.raw_name))
                .emit();
        }
    }
}
