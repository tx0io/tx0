use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::loops::body;
use crate::syntax::{FUNCTIONS, variable_name};

rule! {
    /// `for ($i = 0; $i < $n; $i++) { ... $i++; ... }`: the counter is changed in the body
    /// as well as in the loop header, so the loop skips or repeats elements in a way that
    /// is hard to follow. A `while` loop says that the body controls the counter.
    ForCounterModifiedInBody,
    "for-counter-modified-in-body",
    Recommended,
    Warning,
    ["smell"],
    "the counter of a `for` loop is also changed in its body",
}

/// The variable a node assigns or counts up or down, if any.
fn changed(node: SyntaxNode<'_>) -> Option<&str> {
    match node.kind() {
        ASSIGN_EXPR => variable_name(node.first_child()?),
        POSTFIX_EXPR | PREFIX_EXPR => {
            let token = if node.kind() == POSTFIX_EXPR { node.last_token()? } else { node.first_token()? };
            matches!(token.kind(), PLUS2 | MINUS2).then(|| variable_name(node.first_child()?)).flatten()
        }
        _ => None,
    }
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for stmt in cx.nodes_of(FOR_STMT) {
        let Some(update) = stmt.child(FOR_UPDATE) else { continue };
        let counters: Vec<&str> = update.children().filter_map(changed).collect();
        if counters.is_empty() {
            continue;
        }
        let Some(body) = body(stmt) else { continue };
        let hit = body.descendants().find(|d| {
            changed(*d).is_some_and(|v| counters.contains(&v))
                && d.ancestors().take_while(|a| *a != body).all(|a| !FUNCTIONS.contains(&a.kind()))
        });
        if let Some(hit) = hit {
            found.push((hit, changed(hit).unwrap_or_default().to_owned()));
        }
    }
    for (hit, name) in found {
        cx.report(hit, format!("the loop counter `${name}` is changed in the body")).emit();
    }
}
