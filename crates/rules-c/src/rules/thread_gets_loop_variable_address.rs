use tx0_c::kind::{
    AMP, ASSIGN_EXPR, CALL_EXPR, CAST_EXPR, DO_STMT, FOR_STMT, FUNCTION_DEF, MINUS2, NAME_REF, PLUS2,
    POSTFIX_EXPR, PREFIX_EXPR, WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::text;
use super::{as_written, info, library_function};
use crate::facts::{Calls, refers_to};
use crate::scope::{Decl, DeclKind, Scopes};
use crate::syntax::{Call, unparen};

/// `for (i = 0; i < n; i++) pthread_create(&t[i], NULL, work, &i);`: every thread gets the
/// address of the same variable, which the loop goes on changing. When a thread reads it,
/// the loop may have moved on, so threads see the wrong value or the same one, and the
/// read races with the write of the loop. Each thread needs its own copy, such as
/// `&ids[i]`.
///
/// The argument must be the address of a local variable that a loop around the call
/// changes. A wait in the loop after the call, for the thread to end or to signal that it
/// has read the value, leaves the code alone.
pub(crate) struct ThreadGetsLoopVariableAddress(RuleInfo);

impl ThreadGetsLoopVariableAddress {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-gets-loop-variable-address",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "cwe-362"],
            "a new thread is given the address of a variable that the loop around it keeps changing",
        ))
    }
}

impl Default for ThreadGetsLoopVariableAddress {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that start a thread, with the position of the argument it gets.
const STARTS: &[(&[u8], usize)] = &[(b"pthread_create", 3), (b"thrd_create", 2)];

impl Rule for ThreadGetsLoopVariableAddress {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["_create"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names: Vec<&[u8]> = STARTS.iter().map(|s| s.0).collect();
        let calls = Calls::named(cx, &names);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            let Some(&(name, position)) = STARTS.iter().find(|s| s.0 == call.name()) else { continue };
            if !library_function(&scopes, name) {
                continue;
            }
            let Some(argument) = call.arguments().and_then(|a| a.get(position).copied()) else { continue };
            let Some(variable) = address_of(argument) else { continue };
            let Some(decl) = scopes.decl_of(variable).filter(|d| d.kind == DeclKind::Local) else { continue };
            let changing =
                call.node.ancestors().take_while(|a| a.kind() != FUNCTION_DEF).find(|a| {
                    [FOR_STMT, WHILE_STMT, DO_STMT].contains(&a.kind()) && assigns(&scopes, *a, decl)
                });
            let Some(changing) = changing else { continue };
            if waits_after(changing, call.node) || !as_written(&scopes, call.node) {
                continue;
            }
            let shown = text(decl.name);
            cx.report(
                argument,
                format!("every thread gets the address of `{shown}`, which the loop changes"),
            )
            .note("give each thread its own copy of the value")
            .emit();
        }
    }
}

/// The variable whose address an argument is, through casts: `&i`, `(void *)&i`.
fn address_of(argument: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = unparen(argument);
    while node.kind() == CAST_EXPR {
        node = unparen(node.children().last()?);
    }
    if node.kind() != PREFIX_EXPR || node.child_token(AMP).is_none() {
        return None;
    }
    let operand = unparen(node.first_child()?);
    (operand.kind() == NAME_REF).then_some(operand)
}

/// Whether the loop calls, after the start of the thread, a function that waits for it.
fn waits_after(looped: SyntaxNode<'_>, start: SyntaxNode<'_>) -> bool {
    let after = start.text_range().end;
    looped.descendants().filter(|n| n.text_range().start >= after).filter_map(Call::of).any(|c| {
        let name = c.name();
        name.windows(4).any(|w| w == b"join" || w == b"wait") || name.ends_with(b"_lock")
    })
}

/// Whether a node assigns, increments or decrements a variable; taking its address does
/// not count.
fn assigns(scopes: &Scopes<'_>, node: SyntaxNode<'_>, decl: Decl<'_>) -> bool {
    node.descendants().any(|n| {
        let kind = n.kind();
        let changing = kind == ASSIGN_EXPR
            || ((kind == PREFIX_EXPR || kind == POSTFIX_EXPR)
                && n.child_tokens().any(|t| t.kind() == PLUS2 || t.kind() == MINUS2));
        changing && n.first_child().is_some_and(|t| refers_to(scopes, unparen(t), decl))
    })
}
