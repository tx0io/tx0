use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{FUNCTIONS, variable_name};

rule! {
    /// `function ($row) use ($total) { $total += $row; }`: a variable captured by value is
    /// a copy, so adding to it, appending to it or counting it up inside the closure
    /// changes only the copy, and the total outside stays as it was. Capture it by
    /// reference, `use (&$total)`, or return the value. Closures that return the variable
    /// use the copy on purpose and are left alone.
    CapturedVariableModified,
    "captured-variable-modified",
    Recommended,
    Warning,
    ["bug"],
    "a variable captured by value is updated inside the closure",
}

/// The name of a variable updated in place by `node`: `$x += 1`, `$x .= 's'`, `$x[] = 1`,
/// `$x++` and `--$x`.
fn updated(node: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &str)> {
    match node.kind() {
        ASSIGN_EXPR => {
            let target = node.first_child()?;
            let op = node.child_tokens().next()?.kind();
            if op != EQ && op != QUESTION2_EQ {
                return Some((target, variable_name(target)?));
            }
            if op == EQ && target.kind() == INDEX_EXPR && target.children().nth(1).is_none() {
                let base = target.first_child()?;
                return Some((base, variable_name(base)?));
            }
            None
        }
        POSTFIX_EXPR | PREFIX_EXPR => {
            let token = if node.kind() == POSTFIX_EXPR { node.last_token()? } else { node.first_token()? };
            if !matches!(token.kind(), PLUS2 | MINUS2) {
                return None;
            }
            let target = node.first_child()?;
            Some((target, variable_name(target)?))
        }
        _ => None,
    }
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("use (") && !cx.text().contains("use(") {
        return;
    }
    let mut found = Vec::new();
    for closure in cx.nodes_of(CLOSURE) {
        let captured: Vec<&str> = closure
            .child(CLOSURE_USE)
            .into_iter()
            .flat_map(tx0_syntax::SyntaxNode::children)
            .filter(|v| v.child_token(AMP).is_none())
            .filter_map(|v| v.child(VARIABLE).and_then(variable_name))
            .collect();
        if captured.is_empty() {
            continue;
        }
        let Some(body) = closure.child(BLOCK) else { continue };
        let own = |n: &SyntaxNode<'_>| n.ancestors().find(|a| FUNCTIONS.contains(&a.kind())) == Some(closure);
        let returned: Vec<&str> = body
            .descendants()
            .filter(|d| d.kind() == RETURN_STMT && own(d))
            .flat_map(tx0_syntax::SyntaxNode::descendants)
            .filter_map(variable_name)
            .collect();
        let mut reported: Vec<&str> = Vec::new();
        for node in body.descendants().filter(own) {
            let Some((target, name)) = updated(node) else { continue };
            if captured.contains(&name) && !returned.contains(&name) && !reported.contains(&name) {
                reported.push(name);
                found.push((target, name.to_owned()));
            }
        }
    }
    for (target, name) in found {
        cx.report(target, format!("`${name}` is captured by value, so this update is lost"))
            .note(format!("capture it by reference with `use (&${name})`"))
            .emit();
    }
}
