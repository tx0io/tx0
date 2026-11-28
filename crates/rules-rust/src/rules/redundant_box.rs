use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Box<Box<T>>`, `Rc<Box<T>>` and `Arc<Box<T>>` allocate twice and follow two pointers on
    /// every access. One level gives the same ownership. A `Box<dyn Trait>` inside is left out
    /// when it is needed for a thin pointer.
    RedundantBox, "pointer-in-pointer", Recommended, Warning, ["performance"],
    "a `Box`, `Rc` or `Arc` holds another box, adding an allocation and an indirection for nothing"
}

impl RedundantBox {
    fn run(cx: &mut Context<'_>) {
        for path in cx.nodes_of(PATH_TYPE) {
            let outer = path_text(path);
            let outer_name = outer.rsplit("::").next().unwrap_or("");
            if !matches!(outer_name, "Box" | "Rc" | "Arc") {
                continue;
            }
            let Some(args) = path.descendants().find(|d| d.kind() == GENERIC_ARGS) else { continue };
            let Some(inner) = args.descendants().find(|d| d.kind() == PATH_TYPE) else { continue };
            let inner_text = path_text(inner);
            if inner_text.rsplit("::").next() != Some("Box") {
                continue;
            }
            if inner.descendants().any(|d| d.kind() == DYN_TRAIT_TYPE) || cx.text_of(inner).contains("dyn ") {
                continue;
            }
            cx.report(path, format!("`{outer_name}<Box<..>>` allocates twice")).emit();
        }
    }
}
