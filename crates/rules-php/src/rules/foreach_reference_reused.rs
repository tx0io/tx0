use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{FUNCTIONS, variable_name};

rule! {
    /// `foreach ($a as &$v) {}` followed by `foreach ($a as $v) {}`: after the first loop
    /// `$v` is still a reference to the last element, so the second loop writes every
    /// value it visits into that element, and the array ends with its last element
    /// replaced. `unset($v)` after the first loop breaks the reference.
    ForeachReferenceReused,
    "foreach-reference-reused",
    Default,
    Error,
    ["bug"],
    "a `foreach` reference variable is reused as a value variable without `unset`",
}

/// The value variable of a `foreach`, and whether it is taken by reference.
fn value(stmt: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, bool)> {
    // The subject, the key if any, the value and the body.
    let children: Vec<_> = stmt.children().collect();
    let var = *children.get(children.len().checked_sub(2)?)?;
    if children.len() < 3 {
        return None;
    }
    variable_name(var)?;
    let by_reference =
        var.first_token().and_then(tx0_syntax::SyntaxToken::prev_token).is_some_and(|t| t.kind() == AMP);
    Some((var, by_reference))
}

fn scope(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    node.ancestors().find(|a| FUNCTIONS.contains(&a.kind()))
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("&$") {
        return;
    }
    let loops: Vec<_> = cx.nodes_of(FOREACH_STMT).filter_map(|s| Some((s, value(s)?))).collect();
    let unsets: Vec<_> = cx.nodes_of(UNSET_STMT).collect();
    let mut found = Vec::new();
    for (i, &(first, (var, by_reference))) in loops.iter().enumerate() {
        if !by_reference {
            continue;
        }
        let name = variable_name(var).unwrap_or_default();
        let end = first.text_range().end;
        let Some(&(second, (other, _))) = loops[i + 1..].iter().find(|(s, (v, _))| {
            s.text_range().start >= end
                && scope(*s) == scope(first)
                && variable_name(*v) == Some(name)
                && first.parent().is_some_and(|block| s.ancestors().any(|a| a == block))
        }) else {
            continue;
        };
        let start = second.text_range().start;
        let unset = unsets.iter().any(|u| {
            let r = u.text_range();
            r.start >= end && r.start < start && u.children().any(|c| variable_name(c) == Some(name))
        });
        // A plain assignment in between, as `$v = null`, does not break the reference either.
        if !unset
            && other
                .first_token()
                .and_then(tx0_syntax::SyntaxToken::prev_token)
                .is_none_or(|t| t.kind() != AMP)
        {
            found.push((other, var, name.to_owned()));
        }
    }
    for (other, var, name) in found {
        cx.report(other, format!("`${name}` is still a reference from an earlier loop"))
            .label(var, "bound by reference here")
            .note(format!("call `unset(${name})` after the first loop"))
            .emit();
    }
}
