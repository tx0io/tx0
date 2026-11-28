use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Rc<String>` points to a `String` that points to the text: two allocations and two
    /// indirections. `Rc<str>` and `Arc<[T]>` keep the data next to the counts, and a shared
    /// buffer cannot be grown anyway.
    RcString, "shared-owned-buffer", Strict, Warning, ["performance"],
    "an `Rc` or `Arc` holds a `String` or `Vec`, adding a second allocation where `Rc<str>` or `Rc<[T]>` has one"
}

impl RcString {
    fn run(cx: &mut Context<'_>) {
        for path in cx.nodes_of(PATH_TYPE) {
            let outer = path_text(path);
            let outer_name = outer.rsplit("::").next().unwrap_or("");
            if !matches!(outer_name, "Rc" | "Arc") {
                continue;
            }
            let Some(args) = path.descendants().find(|d| d.kind() == GENERIC_ARGS) else { continue };
            let Some(inner) = args.descendants().find(|d| d.kind() == PATH_TYPE) else { continue };
            let inner_name = path_text(inner);
            let better = match inner_name.rsplit("::").next() {
                Some("String") => "str",
                Some("Vec") => "[T]",
                Some("PathBuf") => "Path",
                _ => continue,
            };
            cx.report(path, format!("`{outer_name}<{better}>` holds the data with one allocation less"))
                .emit();
        }
    }
}
