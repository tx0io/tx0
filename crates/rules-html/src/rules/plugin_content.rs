//! An `object` or `embed` that loads a Flash movie or a Java applet. Browsers removed
//! these plugins; the content does not show, and the plugins were a long series of
//! security holes.

use tx0_rule::Context;

use super::at_tag;
use crate::doc::Doc;

declare!(
    PluginContent,
    "plugin-content",
    Recommended,
    ["security", "bug"],
    "an embedded object needs a browser plugin that no longer exists"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        if !matches!(element.name.as_str(), "object" | "embed") {
            continue;
        }
        let kind = element.lower("type").unwrap_or_default();
        let url = element.lower("data").or_else(|| element.lower("src")).unwrap_or_default();
        let classid = element.lower("classid").unwrap_or_default();
        let flash = kind.contains("shockwave-flash")
            || url.split(['?', '#']).next().is_some_and(|u| {
                std::path::Path::new(u).extension().is_some_and(|e| e.eq_ignore_ascii_case("swf"))
            });
        let java = kind.starts_with("application/x-java") || classid.starts_with("java:");
        if flash || java || classid.starts_with("clsid:") {
            let what = if flash {
                "Flash"
            } else if java {
                "Java"
            } else {
                "ActiveX"
            };
            at_tag(
                cx,
                &doc,
                element,
                format!("the {what} content needs a plugin that browsers no longer run"),
            );
        }
    }
}
