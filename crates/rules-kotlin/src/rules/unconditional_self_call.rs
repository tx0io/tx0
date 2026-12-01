use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::*;

/// `fun size(): Int = size()` and a function whose first statement is a call to itself with
/// the same arguments recurse until the stack overflows. This is often a member that meant
/// to delegate to a field or to `super`. Functions with annotations, `expect` and `actual`
/// functions, and names that the file also imports are left out, as the call may pick
/// another function of the same name. So are calls whose name is a parameter or local
/// variable in scope, as `override fun decode(v) = decode(v)` inside a function
/// that takes a lambda `decode`: in Kotlin the nearer name wins, and that is no recursion.
pub(crate) struct UnconditionalSelfCall(RuleInfo);

impl UnconditionalSelfCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "unconditional-self-call",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a function calls itself with its own arguments before doing anything else, and never returns",
        ))
    }
}

impl Default for UnconditionalSelfCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnconditionalSelfCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let imports = Imports::of(cx);
        let scopes = Scopes::of(cx);
        let mut counts = std::collections::BTreeMap::new();
        for decl in cx.nodes_of(FUN_DECL) {
            if let Some(name) = name_of(decl) {
                *counts.entry(name).or_insert(0) += 1;
            }
        }
        for decl in cx.nodes_of(FUN_DECL) {
            let Some(name) = name_of(decl) else { continue };
            if counts.get(name).copied().unwrap_or(0) != 1
                || decl.child(RECEIVER_TYPE).is_some()
                || decl.child(MODIFIERS).is_some_and(|m| m.child(ANNOTATION).is_some())
                || has_modifier(decl, ACTUAL_KW)
                || has_modifier(decl, EXPECT_KW)
                || imports.names.contains_key(name)
            {
                continue;
            }
            let Some(body) = function_body(decl) else { continue };
            let first = if body.kind() == BLOCK { statements(body).first().copied() } else { Some(body) };
            let Some(mut first) = first else { continue };
            if first.kind() == RETURN_EXPR {
                let Some(value) = first.first_child() else { continue };
                first = value;
            }
            let Some(call) = Call::of(unparen(first)) else { continue };
            if call.callee.kind() != NAME_REF || call.name() != Some(name) || !call.lambdas().is_empty() {
                continue;
            }
            if scopes.var_of(call.callee).is_some_and(|v| v.kind != VarKind::Function)
                || shadowed(decl, call.node, name)
            {
                continue;
            }
            let params: Vec<_> = params(decl).iter().filter_map(|p| name_of(*p)).collect();
            let args = call.args();
            let same = args.len() == params.len()
                && call.node.child(ARG_LIST).is_some_and(|l| !text(l).contains('='))
                && args.iter().zip(&params).all(|(a, p)| a.kind() == NAME_REF && text(*a) == *p);
            if !same {
                continue;
            }
            cx.report(call.node, format!("`{name}` calls itself with the same arguments and never returns"))
                .note("call the field, the delegate or `super` that was meant")
                .emit();
        }
    }
}

/// Whether a parameter of a function or lambda around the call, or a local variable declared
/// in a block around it, has the name, so that the call reaches that and
/// not the function.
fn shadowed(decl: tx0_syntax::SyntaxNode<'_>, call: tx0_syntax::SyntaxNode<'_>, name: &str) -> bool {
    let named = |n: tx0_syntax::SyntaxNode<'_>| name_of(n) == Some(name);
    call.ancestors().any(|a| {
        let kind = a.kind();
        if kind == FUN_DECL || kind == LAMBDA_EXPR {
            return a.descendants().filter(|p| p.kind() == PARAM).any(|p| {
                named(p) && p.ancestors().find(|o| o.kind() == FUN_DECL || o.kind() == LAMBDA_EXPR) == Some(a)
            });
        }
        // Local variables; the properties of a class do not hide its functions.
        a != decl && kind == BLOCK && a.children().any(|c| c.kind() == PROPERTY_DECL && named(c))
    })
}
