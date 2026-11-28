//! A viewport meta element with `user-scalable=no` or a `maximum-scale` below 2. People
//! with low vision cannot zoom the page on phones that honor it, which WCAG 2.2 asks to
//! allow up to 200 %.

use tx0_rule::Context;

use super::at_attr;
use crate::doc::Doc;

declare!(
    ViewportBlocksZoom,
    "viewport-blocks-zoom",
    Recommended,
    ["accessibility"],
    "the viewport settings keep users from zooming"
);

fn check(cx: &mut Context<'_>) {
    let doc = Doc::of(cx);
    for (_, meta) in doc.named("meta") {
        if meta.lower("name").as_deref() != Some("viewport") {
            continue;
        }
        let Some(content) = meta.lower("content") else { continue };
        for setting in content.split([',', ';']) {
            let Some((key, value)) = setting.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            let blocks = match key {
                "user-scalable" => value == "no" || value == "0",
                "maximum-scale" => value.parse::<f64>().is_ok_and(|v| v < 2.0),
                _ => false,
            };
            if blocks {
                at_attr(
                    cx,
                    &doc,
                    meta,
                    "content",
                    format!("`{key}={value}` keeps users from zooming the page"),
                );
                break;
            }
        }
    }
}
