use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::FUNCTIONS;

rule! {
    /// `function save(): void { return $id; }`: a function declared `void` cannot return
    /// a value, and one declared `never` cannot return at all. PHP stops with a compile
    /// error.
    ValueReturnedFromVoid,
    "value-returned-from-void",
    Default,
    Error,
    ["bug"],
    "a function declared `void` or `never` returns",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("void") && !cx.text().contains("never") {
        return;
    }
    let mut found = Vec::new();
    for stmt in cx.nodes_of(RETURN_STMT) {
        let Some(function) = stmt.ancestors().find(|a| FUNCTIONS.contains(&a.kind())) else { continue };
        let Some(ty) = function.child(RETURN_TYPE).and_then(tx0_syntax::SyntaxNode::first_child) else {
            continue;
        };
        if ty.kind() != NAMED_TYPE {
            continue;
        }
        let ty = ty.text().to_ascii_lowercase();
        let has_value = stmt.first_child().is_some();
        if ty == b"never" {
            found.push((stmt, "a function declared `never` returns"));
        } else if ty == b"void" && has_value {
            found.push((stmt, "a function declared `void` returns a value"));
        }
    }
    for (stmt, message) in found {
        cx.report(stmt, message).emit();
    }
}
