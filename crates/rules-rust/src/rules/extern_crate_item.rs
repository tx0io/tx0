use tx0_rule::Context;
use tx0_rust::kind::*;

declare! {
    /// Since the 2018 edition, dependencies from `Cargo.toml` are in scope without
    /// `extern crate`; `use` brings in macros as well. The declaration remains useful only for
    /// `alloc`, `test` and other crates that are not dependencies.
    ExternCrateItem, "extern-crate-item", Strict, Warning, ["style"],
    "`extern crate` declares a dependency that the 2018 edition and later find without it"
}

impl ExternCrateItem {
    fn run(cx: &mut Context<'_>) {
        for item in cx.nodes_of(EXTERN_CRATE) {
            let Some(name) = item.child(NAME).or_else(|| item.descendants().find(|d| d.kind() == NAME))
            else {
                continue;
            };
            let written = cx.text_of(name);
            if matches!(written, "alloc" | "core" | "std" | "test" | "proc_macro" | "self") {
                continue;
            }
            cx.report(item, format!("`extern crate {written}` is not needed since the 2018 edition")).emit();
        }
    }
}
