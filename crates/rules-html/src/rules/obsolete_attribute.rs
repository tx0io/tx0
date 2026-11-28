//! An attribute that the HTML standard lists as obsolete and that has no effect or a
//! replacement: `language` on `script`, `charset` and `rev` on links, `longdesc`,
//! `summary` on tables, `scope` on `td`, `manifest` on `html`, and others.

use tx0_rule::Context;

use crate::doc::Doc;

declare!(
    ObsoleteAttribute,
    "obsolete-attribute",
    Recommended,
    ["maintainability"],
    "an element uses an obsolete attribute"
);

/// Obsolete attributes, the elements they are obsolete on (empty for all), and what to
/// do instead.
const OBSOLETE: &[(&str, &[&str], &str)] = &[
    ("charset", &["a", "link", "script"], "remove it; resources are UTF-8"),
    ("coords", &["a"], "use `area` for image maps"),
    ("shape", &["a"], "use `area` for image maps"),
    ("methods", &["a", "link"], "remove it"),
    ("urn", &["a", "link"], "remove it"),
    ("rev", &["a", "link"], "use `rel` with the opposite keyword"),
    ("datapagesize", &["table"], "remove it"),
    ("datasrc", &[], "use script"),
    ("datafld", &[], "use script"),
    ("dataformatas", &[], "use script"),
    ("longdesc", &["img", "iframe"], "link to the description, or use `aria-describedby`"),
    ("lowsrc", &["img"], "use a progressive image format"),
    ("target", &["link"], "remove it"),
    ("version", &["html"], "remove it"),
    ("profile", &["head"], "use `link rel=\"profile\"`"),
    ("manifest", &["html"], "use a service worker; application caches were removed"),
    ("scheme", &["meta"], "put the scheme into the value"),
    ("archive", &["object"], "remove it"),
    ("classid", &["object"], "use `data` and `type`"),
    ("code", &["object"], "use `data` and `type`"),
    ("codebase", &["object"], "use `data` and `type`"),
    ("codetype", &["object"], "use `data` and `type`"),
    ("declare", &["object"], "repeat the object where it is used"),
    ("standby", &["object"], "show a placeholder with CSS"),
    ("language", &["script"], "remove it; `type` covers it"),
    ("event", &["script"], "use script that listens to the event"),
    ("for", &["script"], "use script that listens to the event"),
    ("summary", &["table"], "use a `caption` or a paragraph"),
    ("axis", &["td", "th"], "use `scope` on `th`"),
    ("abbr", &["td"], "use text or `title`"),
    ("scope", &["td"], "use `th` for header cells"),
    ("nohref", &["area"], "leave out `href`"),
    ("type", &["ul"], "use the CSS `list-style-type`"),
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
            let Some((_, on, instead)) = OBSOLETE.iter().find(|(n, _, _)| *n == attr.name) else { continue };
            if !on.is_empty() && !on.contains(&element.name.as_str()) {
                continue;
            }
            let tag = doc.written_name(element);
            cx.report(
                doc.attr_node(attr),
                format!("`{}` on a `{tag}` is obsolete; {instead}", attr.raw_name),
            )
            .emit();
        }
    }
}
