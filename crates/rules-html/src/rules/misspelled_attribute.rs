//! An attribute that HTML does not define but that is one letter away from one it does,
//! such as `herf`, `scr`, `clas` or `widht`. The browser ignores it, so the link, image
//! or class it was meant to set is missing.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    MisspelledAttribute,
    "misspelled-attribute",
    Recommended,
    ["bug"],
    "an attribute name is a misspelling of an HTML attribute"
);

const KNOWN: &[&str] = &[
    "accept",
    "accesskey",
    "action",
    "align",
    "allow",
    "alt",
    "async",
    "autocomplete",
    "autofocus",
    "autoplay",
    "charset",
    "checked",
    "cite",
    "class",
    "cols",
    "colspan",
    "content",
    "contenteditable",
    "controls",
    "coords",
    "crossorigin",
    "data",
    "datetime",
    "decoding",
    "default",
    "defer",
    "dir",
    "dirname",
    "disabled",
    "download",
    "draggable",
    "enctype",
    "enterkeyhint",
    "for",
    "form",
    "formaction",
    "headers",
    "height",
    "hidden",
    "high",
    "href",
    "hreflang",
    "inert",
    "inputmode",
    "integrity",
    "ismap",
    "itemprop",
    "kind",
    "label",
    "lang",
    "list",
    "loading",
    "loop",
    "low",
    "max",
    "maxlength",
    "media",
    "method",
    "min",
    "minlength",
    "multiple",
    "muted",
    "name",
    "nonce",
    "novalidate",
    "open",
    "optimum",
    "pattern",
    "ping",
    "placeholder",
    "popover",
    "poster",
    "preload",
    "readonly",
    "referrerpolicy",
    "rel",
    "required",
    "reversed",
    "role",
    "rows",
    "rowspan",
    "sandbox",
    "scope",
    "selected",
    "shape",
    "size",
    "sizes",
    "slot",
    "span",
    "spellcheck",
    "src",
    "srcdoc",
    "srclang",
    "srcset",
    "start",
    "step",
    "style",
    "tabindex",
    "target",
    "title",
    "translate",
    "type",
    "usemap",
    "value",
    "width",
    "wrap",
    "abbr",
    "align",
    "alink",
    "archive",
    "axis",
    "background",
    "bgcolor",
    "border",
    "cellpadding",
    "cellspacing",
    "char",
    "charoff",
    "classid",
    "clear",
    "code",
    "codebase",
    "codetype",
    "color",
    "compact",
    "declare",
    "face",
    "frame",
    "frameborder",
    "hspace",
    "language",
    "link",
    "longdesc",
    "lowsrc",
    "manifest",
    "marginheight",
    "marginwidth",
    "methods",
    "nohref",
    "noshade",
    "nowrap",
    "profile",
    "rev",
    "rules",
    "scheme",
    "scrolling",
    "standby",
    "summary",
    "text",
    "urn",
    "valign",
    "version",
    "vlink",
    "vspace",
    "event",
    "is",
    "itemscope",
    "itemtype",
    "itemid",
    "itemref",
    "xmlns",
    "fetchpriority",
    "blocking",
    "popovertarget",
    "autocapitalize",
    "autocorrect",
    "playsinline",
    "allowfullscreen",
    "nomodule",
    "formmethod",
    "formenctype",
    "formtarget",
    "accept-charset",
    "http-equiv",
    "property",
    "about",
    "typeof",
    "resource",
    "prefix",
    "vocab",
];

/// Whether two names differ by one inserted, removed or replaced letter, or by two
/// neighboring letters swapped.
fn one_edit(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (ra, rb) = (&a[prefix..], &b[prefix..]);
    match ra.len().cmp(&rb.len()) {
        std::cmp::Ordering::Equal => {
            ra[1..] == rb[1..] || (ra.len() >= 2 && ra[0] == rb[1] && ra[1] == rb[0] && ra[2..] == rb[2..])
        }
        std::cmp::Ordering::Greater => ra[1..] == *rb,
        std::cmp::Ordering::Less => *ra == rb[1..],
    }
}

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
            let name = attr.name.as_str();
            if name.len() < 3
                || KNOWN.contains(&name)
                || name.starts_with("on")
                || name.contains(['-', ':', '[', '(', '@', '.', '*', '#'])
            {
                continue;
            }
            if let Some(meant) = KNOWN.iter().find(|k| k.len() >= 3 && one_edit(name, k)) {
                if element.has(meant) {
                    continue;
                }
                cx.report(
                    doc.attr_node(attr),
                    format!("`{}` is not an HTML attribute; `{meant}` was probably meant", attr.raw_name),
                )
                .emit();
            }
        }
    }
}
