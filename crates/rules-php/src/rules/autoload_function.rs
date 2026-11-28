use tx0_php::kind::{FUNCTION_DECL, NAME};
use tx0_rule::Context;

rule! {
    /// `function __autoload($class)`: PHP 8 no longer calls a function of this name to
    /// load classes, and declaring it is a compile error. `spl_autoload_register` takes
    /// the loader instead.
    AutoloadFunction,
    "autoload-function",
    Default,
    Error,
    ["bug"],
    "a global `__autoload` function is declared",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("__autoload") && !cx.text().contains("__AUTOLOAD") {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(FUNCTION_DECL)
        .filter_map(|f| f.child(NAME))
        .filter(|n| n.text().eq_ignore_ascii_case(b"__autoload"))
        .collect();
    for name in found {
        cx.report(name, "`__autoload` is no longer supported since PHP 8.0")
            .note("register the loader with `spl_autoload_register`")
            .emit();
    }
}
