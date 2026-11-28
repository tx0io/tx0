use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `if let Some(_) = x`, `if let Ok(_) = r` and `if let None = x` bind nothing; `is_some()`,
    /// `is_ok()` and `is_none()` say the same.
    IfLetOnlyChecks, "pattern-match-only-checks", Strict, Warning, ["style"],
    "`if let Some(_) = x` matches only to test the variant, which `x.is_some()` says"
}

impl IfLetOnlyChecks {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(LET_EXPR) {
            let Some(pattern) = expr.first_child() else { continue };
            let method = match pattern.kind() {
                TUPLE_STRUCT_PAT => {
                    let inner: Vec<_> = pattern.children().filter(|c| c.kind() != PATH).collect();
                    if inner.len() != 1 || inner[0].kind() != WILDCARD_PAT {
                        continue;
                    }
                    match path_text(pattern).as_str() {
                        "Some" => "is_some()",
                        "Ok" => "is_ok()",
                        "Err" => "is_err()",
                        _ => continue,
                    }
                }
                PATH_PAT if path_text(pattern) == "None" => "is_none()",
                _ => continue,
            };
            cx.report(expr, format!("`{method}` tests this without a pattern")).emit();
        }
    }
}
