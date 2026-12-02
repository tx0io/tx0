use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::unparen;

rule! {
    /// `include $page;` or `require $dir . $file;`: a path that depends on a variable
    /// decides at run time which code runs, so a value that can be influenced, even
    /// indirectly through a database or configuration, becomes code execution. Paths
    /// built from `__DIR__`, constants and literals only, also through `dirname` or
    /// Laravel's path helpers such as `base_path('routes/web.php')`, are left alone.
    DynamicInclude,
    "dynamic-include",
    Strict,
    Warning,
    ["security", "cwe-98"],
    "a file is included from a path that depends on a variable",
}

/// Whether a path is made of literals, constants and `__DIR__`-like names only.
fn fixed(path: SyntaxNode<'_>) -> bool {
    std::iter::once(path).chain(path.descendants()).all(|n| {
        matches!(n.kind(), LITERAL | NAME_EXPR | CLASS_CONST | BINARY_EXPR | PAREN_EXPR | ARG_LIST)
            || n.kind() == CALL_EXPR
                && crate::syntax::Call::of(n).is_some_and(|c| {
                    matches!(
                        c.name(),
                        "dirname"
                            | "basename"
                            | "base_path"
                            | "app_path"
                            | "config_path"
                            | "database_path"
                            | "resource_path"
                            | "storage_path"
                            | "public_path"
                            | "lang_path"
                    )
                })
    })
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("include") && !cx.text_has("require") {
        return;
    }
    let found: Vec<_> = cx
        .nodes_of(INCLUDE_EXPR)
        .filter(|inc| inc.first_child().map(unparen).is_some_and(|p| !fixed(p)))
        .collect();
    for inc in found {
        cx.report(inc, "the included path depends on a variable")
            .note("include from a fixed list of files")
            .emit();
    }
}
