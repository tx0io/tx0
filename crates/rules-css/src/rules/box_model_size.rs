//! `width` or `height` together with padding or a border in one block, without
//! `box-sizing`. With the default box model the element ends up wider or taller than the
//! value says.

use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::syntax::declarations;

declare!(
    BoxModelSize,
    "box-model-size",
    Strict,
    ["smell"],
    "a size is set together with padding or border without box-sizing"
);

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for block in cx.nodes_of(BLOCK) {
        let decls: Vec<_> = declarations(block).collect();
        if decls.iter().any(|d| d.name() == "box-sizing") {
            continue;
        }
        let size = decls.iter().find(|d| {
            matches!(d.name().as_str(), "width" | "height")
                && !matches!(d.value_text().as_str(), "auto" | "100%" | "0")
        });
        let extra = decls.iter().any(|d| {
            let n = d.name();
            (n.starts_with("padding") || n == "border" || n.starts_with("border-") && n.ends_with("width"))
                && !matches!(d.value_text().as_str(), "0" | "none")
        });
        if let (Some(size), true) = (size, extra) {
            found.push(size.node);
        }
    }
    for node in found {
        cx.report(node, "padding and borders add to this size; set `box-sizing: border-box`").emit();
    }
}
