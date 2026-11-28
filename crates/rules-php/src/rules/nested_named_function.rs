use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{Call, FUNCTIONS, string_value};

rule! {
    /// A named function declared inside another function or method: it is declared when
    /// the outer function runs, so a second call stops with "cannot redeclare". A closure
    /// or a top-level function does what was meant. Declarations guarded by
    /// `function_exists` are left alone.
    NestedNamedFunction,
    "nested-named-function",
    Recommended,
    Warning,
    ["bug"],
    "a named function is declared inside another function",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for decl in cx.nodes_of(FUNCTION_DECL) {
        if !decl.ancestors().any(|a| FUNCTIONS.contains(&a.kind())) {
            continue;
        }
        let Some(name) = decl.child(NAME) else { continue };
        let lower = String::from_utf8_lossy(name.text()).to_ascii_lowercase();
        let guarded = decl.ancestors().filter(|a| a.kind() == IF_STMT).any(|stmt| {
            stmt.first_child().is_some_and(|c| {
                std::iter::once(c).chain(c.descendants()).filter_map(Call::of).any(|call| {
                    call.name() == "function_exists"
                        && call
                            .arg(0)
                            .and_then(string_value)
                            .is_some_and(|s| s.trim_start_matches('\\').eq_ignore_ascii_case(&lower))
                })
            })
        });
        if !guarded {
            found.push(name);
        }
    }
    for name in found {
        let text = crate::syntax::text(name);
        cx.report(name, format!("`{text}` is declared inside another function"))
            .note("a second call of the outer function fails; use a closure or move it out")
            .emit();
    }
}
