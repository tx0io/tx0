use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `mod config { mod config { ... } }` or `mod config;` inside `config.rs` makes paths like
    /// `config::config::Settings`. The inner level usually adds nothing.
    ModuleInception, "module-named-like-parent", Strict, Warning, ["style"],
    "a module contains a module of the same name, as `foo::foo`"
}

impl ModuleInception {
    fn run(cx: &mut Context<'_>) {
        let path = cx.path();
        let file = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".rs");
        let parent_dir = path.rsplit('/').nth(1).unwrap_or("");
        for module in cx.nodes_of(MODULE) {
            let Some(name) = item_name(module) else { continue };
            let outer = module.ancestors().find(|a| a.kind() == MODULE).and_then(item_name);
            let file_module = if file == "mod" { parent_dir } else { file };
            let same = match outer {
                Some(o) => o == name,
                None => file_module == name && file != "lib" && file != "main",
            };
            if same {
                cx.report(
                    module.child(NAME).unwrap_or(module),
                    format!("the module `{name}` is inside a module of the same name"),
                )
                .emit();
            }
        }
    }
}
