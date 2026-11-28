use tx0_rule::Context;
use tx0_rust::kind::{ASSIGN_EXPR, BLOCK, CLOSURE_EXPR, MACRO_CALL, METHOD_CALL_EXPR, MUT_KW, REF_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::{MethodCall, macro_args, macro_name, text};

declare! {
    /// `debug_assert!(stack.pop().is_some())` pops only in debug builds: release builds leave
    /// out the whole assertion, and with it the effect. The effect belongs before the
    /// assertion, which then checks its result.
    DebugAssertSideEffect, "debug-assert-side-effect", Recommended, Warning, ["bug"],
    "the condition of a `debug_assert!` changes state, which release builds skip"
}

/// Methods that change their receiver, by the conventions of the standard library.
const MUTATING: [&str; 13] = [
    "push",
    "pop",
    "insert",
    "remove",
    "next",
    "clear",
    "drain",
    "append",
    "extend",
    "retain",
    "swap_remove",
    "push_back",
    "pop_front",
];

fn mutates(node: SyntaxNode<'_>) -> Option<String> {
    // Effects inside a block or closure of the condition may be on its own locals.
    let local = |d: SyntaxNode<'_>| {
        d != node
            && (matches!(node.kind(), BLOCK | CLOSURE_EXPR)
                || d.ancestors().take_while(|a| *a != node).any(|a| matches!(a.kind(), BLOCK | CLOSURE_EXPR)))
    };
    for d in std::iter::once(node).chain(node.descendants()).filter(|d| !local(*d)) {
        match d.kind() {
            ASSIGN_EXPR => return Some("an assignment".to_owned()),
            REF_EXPR if d.child_token(MUT_KW).is_some() => return Some("a `&mut` borrow".to_owned()),
            METHOD_CALL_EXPR => {
                if let Some(call) = MethodCall::of(d)
                    && MUTATING.contains(&text(call.name))
                {
                    return Some(format!("`{}()`", text(call.name)));
                }
            }
            _ => {}
        }
    }
    None
}

impl DebugAssertSideEffect {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            if !name.starts_with("debug_assert") {
                continue;
            }
            let Some(args) = macro_args(call) else { continue };
            let checked =
                if name == "debug_assert" { &args[..args.len().min(1)] } else { &args[..args.len().min(2)] };
            if let Some(effect) = checked.iter().find_map(|a| mutates(*a)) {
                cx.report(call, format!("{effect} in `{name}!` happens only in debug builds")).emit();
            }
        }
    }
}
