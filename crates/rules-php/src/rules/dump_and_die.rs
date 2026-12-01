use tx0_php::kind::{FUNCTION_DECL, METHOD_CALL};
use tx0_rule::Context;

use crate::syntax::{calls, declared_name, lower_method_name};

rule! {
    /// `dd($song)` left in code prints the value and ends the script: a request answers
    /// with a dump of internals instead of its response, and a test run stops at that
    /// test without running the rest. `dd()` and `ddd()` of Laravel and the `VarDumper`
    /// component are reported, and the `->dd()` methods of collections, queries and test
    /// responses, unless the file declares a function of that name itself.
    DumpAndDie,
    "dump-and-die",
    Recommended,
    Warning,
    ["bug"],
    "`dd()` is left in code and ends the request or the test run",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("dd(") {
        return;
    }
    let declared: Vec<String> = cx
        .nodes_of(FUNCTION_DECL)
        .filter_map(declared_name)
        .map(|n| String::from_utf8_lossy(n.text()).to_ascii_lowercase())
        .collect();
    let mut found: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "dd" | "ddd") && !declared.iter().any(|d| d == c.name()))
        .map(|c| c.node)
        .collect();
    found.extend(cx.nodes_of(METHOD_CALL).filter(|c| {
        lower_method_name(*c).is_some_and(|n| n == "dd")
            && c.first_child().is_some_and(|r| r.text() != b"$this")
    }));
    for node in found {
        cx.report(node, "`dd()` prints the value and ends the script here")
            .note("remove it before committing; log the value if it is needed")
            .emit();
    }
}
