use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, call_args, method_calls, method_name, unparen};

rule! {
    /// `->whereRaw("name = '$name'")` or `DB::raw('price * ' . $factor)`: the raw methods
    /// of a query builder put their text into the SQL as written, so a value pasted into
    /// it is not bound and not escaped. Pass values as the bindings argument, as
    /// `whereRaw('name = ?', [$name])`.
    RawQueryFragmentConcatenation,
    "raw-query-fragment-concatenation",
    Recommended,
    Warning,
    ["security", "cwe-89"],
    "a value is pasted into a raw query fragment",
}

const RAW: [&str; 9] = [
    "whereraw",
    "orwhereraw",
    "havingraw",
    "orhavingraw",
    "orderbyraw",
    "selectraw",
    "groupbyraw",
    "raw",
    "fromraw",
];

/// Whether a value is a number, a constant or escaped, so that pasting it is safe.
fn safe(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    match node.kind() {
        LITERAL | CAST_EXPR | NAME_EXPR | CLASS_CONST => true,
        CALL_EXPR => Call::of(node).is_some_and(|c| {
            c.name().starts_with("int") || c.name().contains("escape") || c.name().contains("quote")
        }),
        METHOD_CALL => method_name(node).is_some_and(|n| {
            n.contains("wrap")
                || n.contains("quote")
                || n.contains("escape")
                || n.contains("grammar")
                || n.contains("column")
                || n.contains("table")
                || n.contains("prefix")
        }),
        _ => false,
    }
}

fn pasted(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let node = unparen(node);
    match node.kind() {
        BINARY_EXPR if node.child_tokens().next().is_some_and(|t| t.kind() == DOT) => {
            node.children().find_map(|c| {
                if matches!(unparen(c).kind(), BINARY_EXPR | INTERPOLATED_STRING) {
                    pasted(c)
                } else if safe(c) {
                    None
                } else {
                    Some(c)
                }
            })
        }
        INTERPOLATED_STRING => node.children().filter(|p| p.kind() != STRING_FRAGMENT).find_map(|p| {
            let value = if p.kind() == INTERPOLATION { p.first_child()? } else { p };
            (!safe(value)).then_some(value)
        }),
        _ => None,
    }
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("Raw(") && !cx.text().contains("raw(") {
        return;
    }
    let mut found = Vec::new();
    for (call, name) in method_calls(cx) {
        if !RAW.contains(&name.as_str()) {
            continue;
        }
        // `$this->raw(...)` and the like are other methods of the same name.
        if name == "raw" && call.kind() != STATIC_CALL {
            continue;
        }
        if let Some(value) = call_args(call).next().and_then(pasted) {
            found.push((value, call));
        }
    }
    for (value, call) in found {
        cx.report(value, "this value is pasted into a raw query fragment")
            .label(call, "the fragment goes into the SQL here")
            .note("pass the value in the bindings argument")
            .emit();
    }
}
