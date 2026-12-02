use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, call_args, method_calls, method_name, unparen};

rule! {
    /// `->whereRaw("name = '$name'")` or `DB::raw('price * ' . $factor)`: the raw methods
    /// of a query builder put their text into the SQL as written, so a value pasted into
    /// it is not bound and not escaped. Pass values as the bindings argument, as
    /// `whereRaw('name = ?', [$name])`.
    ///
    /// A fragment that has `?` placeholders and is given bindings passes its values that
    /// way; what it pastes are column names and aliases, which cannot be bound, and it is
    /// left alone. So are variables named for a column, table, alias or field.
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
        VARIABLE => crate::syntax::variable_name(node).is_some_and(|n| {
            let n = n.to_ascii_lowercase();
            ["column", "table", "alias", "field"].iter().any(|w| n.contains(w))
        }),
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

/// Whether a static call is made on Laravel's `DB` facade.
fn on_db_facade(call: SyntaxNode<'_>) -> bool {
    call.first_child()
        .and_then(crate::syntax::plain_name)
        .is_some_and(|n| n == "db" || n.ends_with("\\facades\\db"))
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("Raw(") && !cx.text_has("raw(") {
        return;
    }
    let mut found = Vec::new();
    for (call, name) in method_calls(cx) {
        if !RAW.contains(&name.as_str()) {
            continue;
        }
        // `$this->raw(...)` and the like are other methods of the same name.
        // `Mail::raw("Hello $name")` sends a mail; only the `DB` facade's `raw` is SQL.
        if name == "raw" && !(call.kind() == STATIC_CALL && on_db_facade(call)) {
            continue;
        }
        let mut args = call_args(call);
        let Some(fragment) = args.next() else { continue };
        let bound = args.next().is_some() && fragment.text().contains(&b'?');
        if bound {
            continue;
        }
        if let Some(value) = pasted(fragment) {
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
