//! `float` together with `position: absolute` or `fixed`. Absolute positioning takes the
//! element out of the flow, and the float is computed as none.

use tx0_css::kind::BLOCK;
use tx0_rule::Context;

use crate::syntax::declarations;

declare!(
    FloatWithAbsolutePosition,
    "float-with-absolute-position",
    Recommended,
    ["bug"],
    "a float has no effect on an absolutely positioned element"
);

fn check(cx: &mut Context<'_>) {
    let blocks: Vec<_> = cx.nodes_of(BLOCK).collect();
    for block in blocks {
        let decls: Vec<_> = declarations(block).collect();
        let positioned = decls
            .iter()
            .rev()
            .find(|d| d.name() == "position")
            .filter(|d| matches!(d.value_text().to_ascii_lowercase().as_str(), "absolute" | "fixed"));
        let Some(position) = positioned else { continue };
        if let Some(float) =
            decls.iter().find(|d| d.name() == "float" && !d.value_text().eq_ignore_ascii_case("none"))
        {
            cx.report(float.node, "`float` has no effect on an absolutely positioned element")
                .label(position.node, "positioned here")
                .emit();
        }
    }
}
