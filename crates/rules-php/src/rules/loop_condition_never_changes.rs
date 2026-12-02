use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use super::loops::{body, leaves};
use crate::scope::Access;
use crate::syntax::{condition, variable_name};

rule! {
    /// `while ($i < 10) { echo $i; }`: the condition reads only local variables and
    /// literals, nothing in the body changes those variables, and nothing leaves the loop,
    /// so a loop that starts never stops. The update was forgotten or changes another
    /// variable.
    ///
    /// Besides assignments, a variable counts as changed by `unset` of it or of one of its
    /// elements, by an assignment to one of its elements, and by being passed to a call,
    /// which can take it by reference, as `array_pop($queue)` does, and by a method call on
    /// it, which can change the object, as `$day->modify('+1 day')` does.
    LoopConditionNeverChanges,
    "loop-condition-never-changes",
    Default,
    Error,
    ["bug"],
    "nothing in a `while` loop changes the variables of its condition",
}

/// The variables of a condition that reads only variables, literals and operators.
fn plain_variables(condition: SyntaxNode<'_>) -> Option<Vec<&str>> {
    let mut names = Vec::new();
    for node in std::iter::once(condition).chain(condition.descendants()) {
        match node.kind() {
            VARIABLE => names.push(variable_name(node)?),
            BINARY_EXPR | PREFIX_EXPR | PAREN_EXPR | LITERAL | NAME_EXPR => {}
            _ => return None,
        }
    }
    (!names.is_empty() && !names.contains(&"this")).then_some(names)
}

fn check(cx: &mut Context<'_>) {
    if cx.nodes_of(WHILE_STMT).next().is_none() && cx.nodes_of(DO_STMT).next().is_none() {
        return;
    }
    let scopes = super::scopes(cx);
    let mut found = Vec::new();
    for stmt in cx.nodes_of(WHILE_STMT).chain(cx.nodes_of(DO_STMT)) {
        let Some(names) = condition(stmt).and_then(plain_variables) else { continue };
        let Some(body) = body(stmt) else { continue };
        if leaves(stmt, body) {
            continue;
        }
        let Some(function) = crate::syntax::enclosing_function(stmt) else { continue };
        let Some(scope) = crate::scope::function_of(&scopes, function) else { continue };
        if scope.dynamic || names.iter().any(|n| scope.references.iter().any(|r| r == n)) {
            continue;
        }
        let range = stmt.text_range();
        let tree = cx.tree();
        let changed = names.iter().any(|name| {
            scope.variables.get(*name).is_some_and(|uses| {
                uses.iter().any(|u| {
                    let at = tree.node(u.node).text_range().start;
                    range.start <= at
                        && at < range.end
                        && (matches!(u.access, Access::Write | Access::ReadWrite)
                            || changed_in_place(tree.node(u.node)))
                })
            })
        });
        // A global or static variable can be changed by the functions the body calls.
        let shared = names.iter().any(|name| {
            scope.variables.get(*name).is_some_and(|uses| {
                uses.iter().filter(|u| u.access == Access::Binding).any(|u| {
                    tree.node(u.node).parent().is_some_and(|p| {
                        matches!(p.kind(), GLOBAL_STMT | STATIC_VAR) || p.child_token(AMP).is_some()
                    })
                })
            })
        });
        if !changed && !shared {
            found.push(stmt);
        }
    }
    for stmt in found {
        cx.report_span(
            crate::syntax::keyword_span(stmt),
            crate::symbol(stmt),
            "the loop body never changes what its condition reads",
        )
        .note("once the condition holds, the loop never ends")
        .emit();
    }
}

/// Whether a use of a variable changes it or its elements without an assignment to the
/// variable itself: inside `unset(...)`, as the array of an assigned element, as an
/// argument of a call, or as the object a method is called on.
fn changed_in_place(variable: SyntaxNode<'_>) -> bool {
    let mut node = variable;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            UNSET_STMT | ARG_LIST => return true,
            // `$day->modify('+1 day')`: a method can change the object it is called on.
            METHOD_CALL => return parent.first_child() == Some(node),
            INDEX_EXPR if parent.first_child() == Some(node) => node = parent,
            ASSIGN_EXPR => return parent.first_child() == Some(node) && node != variable,
            _ => return false,
        }
    }
    false
}
