//! A link to another site that opens in a new tab with `target="_blank"` and no
//! `rel="noopener"` or `noreferrer`. In browsers that do not imply `noopener`, the opened
//! page gets `window.opener` and can send the original tab elsewhere, a phishing trick
//! known as reverse tabnabbing (CWE-1022).

use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::Context;

use super::{absolute_http, tokens};
use crate::doc::Doc;

declare!(
    BlankTargetOpener,
    "blank-target-opener",
    Recommended,
    ["security", "cwe-1022"],
    "a link opens another site in a new tab and gives it access to the opening page"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for element in &doc.elements {
        let url_attr = match element.name.as_str() {
            "a" | "area" => "href",
            "form" => "action",
            _ => continue,
        };
        if element.lower("target").as_deref() != Some("_blank")
            || element.unknown("rel")
            || element.dynamic("target")
        {
            continue;
        }
        let Some(url) = element.value(url_attr) else { continue };
        if !absolute_http(url) {
            continue;
        }
        let rel = element.value("rel").map(tokens).unwrap_or_default();
        if rel.iter().any(|r| r == "noopener" || r == "noreferrer") {
            continue;
        }
        let tag = doc.tag(element);
        let report =
            cx.report(tag, "the new tab can reach this page through `window.opener`; add `rel=\"noopener\"`");
        let report = match element.attr("rel") {
            None => {
                let at = element
                    .attr("target")
                    .map_or(tag.text_range().end, |a| doc.attr_node(a).text_range().end);
                report.fix(
                    Applicability::Safe,
                    "add `rel=\"noopener\"`",
                    vec![Edit { span: Span::new(at, at), replacement: " rel=\"noopener\"".to_owned() }],
                )
            }
            Some(_) => report,
        };
        report.emit();
    }
}
