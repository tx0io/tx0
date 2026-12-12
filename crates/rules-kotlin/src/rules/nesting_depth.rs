use tx0_config::{RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxKind;
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::syntax::*;

/// Counts how deeply `if`, `when`, loops and `try` nest inside a function, lambdas and local
/// functions included. Each level is a condition to keep in mind while reading the innermost
/// code. Only the first place in a function that goes deeper than the maximum is reported. The
/// maximum is the parameter `max`, 4 by default.
pub(crate) struct NestingDepth(RuleInfo);

impl NestingDepth {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "deep-nesting",
            Tier::Strict,
            &["maintainability"],
            "control structures are nested deeper than the configured maximum",
            &[("max", 4, "the deepest nesting of control structures allowed")],
        ))
    }
}

impl Default for NestingDepth {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestingDepth {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        let mut found = Vec::new();
        for (decl, _, body) in measured_functions(cx) {
            if is_local(decl) {
                continue;
            }
            // The depth of each node from that of its parent, which preorder visits first: a
            // walk up from each node would take time in the square of an `else if` chain.
            let mut depths = std::collections::HashMap::new();
            let deep = body.descendants().find_map(|n| {
                let here = match n.parent().and_then(|p| depths.get(&p.id()).copied()) {
                    Some(above) if n.id() != body.id() => above + usize::from(adds_level(n)),
                    _ => depth(n, decl),
                };
                depths.insert(n.id(), here);
                (NESTING.contains(&n.kind()) && here > max).then_some((n, here))
            });
            if let Some(found_here) = deep {
                found.push(found_here);
            }
        }
        for (node, levels) in found {
            cx.report(
                node.first_child().unwrap_or(node),
                format!("this is nested {levels} levels deep, more than {max}"),
            )
            .note("return early, or move the inner part to a function")
            .emit();
        }
    }
}

/// The functions whose size and shape the metrics measure: named functions with a body.
fn measured_functions<'a>(
    cx: &Context<'a>,
) -> impl Iterator<Item = (SyntaxNode<'a>, SyntaxNode<'a>, SyntaxNode<'a>)> + 'a {
    cx.nodes_of(FUN_DECL).filter_map(|decl| Some((decl, decl.child(NAME)?, function_body(decl)?)))
}

const NESTING: [SyntaxKind; 6] = [IF_EXPR, WHEN_EXPR, FOR_STMT, WHILE_STMT, DO_WHILE_STMT, TRY_EXPR];

/// The number of control structures around and including `node` within `function`, where an
/// `else if` adds no level.
fn depth(node: SyntaxNode<'_>, function: SyntaxNode<'_>) -> usize {
    let mut count = 0;
    let mut previous = node;
    for current in std::iter::once(node).chain(node.ancestors()) {
        if current.id() == function.id() {
            break;
        }
        if adds_level(current) {
            count += 1;
        }
        previous = current;
    }
    let _ = previous;
    count
}

/// Whether a node is a control structure that adds a level: an `else if` adds none.
fn adds_level(node: SyntaxNode<'_>) -> bool {
    let else_if = node.kind() == IF_EXPR
        && node
            .parent()
            .is_some_and(|p| p.kind() == IF_EXPR && if_branches(p).1.is_some_and(|e| e.id() == node.id()));
    NESTING.contains(&node.kind()) && !else_if
}
