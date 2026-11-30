use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::*;

/// A broadcast sent with an implicit intent and no receiver permission reaches every app
/// that registers for its action, including ones installed to listen. Whatever the extras
/// carry, account names, tokens or file paths, is then readable by them, and an ordered
/// broadcast can even be answered by them. Naming the target package or component, or
/// requiring a permission, limits who receives it.
///
/// Reported for `sendBroadcast`, `sendOrderedBroadcast` and `sendStickyBroadcast` without
/// a permission (or with `null`), when the intent is plainly implicit: it is made in the
/// function as `Intent(action)` or `Intent()`, without a class, and no `setPackage`,
/// `setClass`, `setComponent`, `package` or `component` is applied to it. Intents from
/// parameters or other functions, local broadcasts and files that import nothing from
/// Android are left alone.
pub(crate) struct BroadcastWithoutPermission(RuleInfo);

impl BroadcastWithoutPermission {
    pub(crate) fn new() -> Self {
        Self(info(
            "broadcast-without-permission",
            Tier::Strict,
            Level::Warning,
            &["security", "android", "cwe-927"],
            "an implicit intent is broadcast without a receiver permission, so any app can receive it",
        ))
    }
}

impl Default for BroadcastWithoutPermission {
    fn default() -> Self {
        Self::new()
    }
}

/// What makes an intent explicit, or names who may receive it.
const TARGETING: &[&str] =
    &["setPackage", "setClass", "setClassName", "setComponent", "package", "component", "`package`"];

impl Rule for BroadcastWithoutPermission {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text_has("Broadcast") || !Imports::of(cx).uses_package("android") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls_named(cx, &["sendBroadcast", "sendOrderedBroadcast", "sendStickyBroadcast"]) {
            if call.receiver().is_some_and(|r| text(r).to_ascii_lowercase().contains("local")) {
                continue;
            }
            let Some(intent) = call.arg(0, "intent") else { continue };
            let permission = call.arg(1, "receiverPermission");
            if permission.is_some_and(|p| !is_literal(p, &[NULL_KW])) {
                continue;
            }
            if call.arg_count() > 2 && call.name() != Some("sendOrderedBroadcast") {
                continue;
            }
            if !implicit(&scopes, intent) {
                continue;
            }
            cx.report(call.node, "the broadcast can be received by any app that asks for its action")
                .note("set the target package or component, or pass a receiver permission")
                .emit();
        }
    }
}

/// Whether an intent expression is plainly implicit: made with an action and no class,
/// and given no target, here or later in its function.
fn implicit(scopes: &Scopes<'_>, intent: SyntaxNode<'_>) -> bool {
    let intent = unparen(intent);
    match intent.kind() {
        CALL_EXPR | DOT_EXPR => made_implicit(intent) && !targets(intent),
        NAME_REF => {
            let Some(var) = scopes.var_of(intent) else { return false };
            if var.kind != VarKind::Local {
                return false;
            }
            let decl = scopes.node(var.decl);
            if !initializer(decl).is_some_and(|i| made_implicit(unparen(i)) && !targets(i)) {
                return false;
            }
            // No target applied to the variable later in its function.
            !var.reads.iter().any(|&r| {
                scopes.node(r).parent().is_some_and(|p| {
                    p.kind() == DOT_EXPR && p.last_token().is_some_and(|t| TARGETING.contains(&token_text(t)))
                })
            })
        }
        _ => false,
    }
}

/// Whether an expression is `Intent(...)` with an action and no class, possibly followed
/// by calls such as `apply` or `putExtra`.
fn made_implicit(expr: SyntaxNode<'_>) -> bool {
    let mut at = expr;
    loop {
        match at.kind() {
            CALL_EXPR => {
                let Some(call) = Call::of(at) else { return false };
                if call.callee.kind() == NAME_REF {
                    if call.name() != Some("Intent") {
                        return false;
                    }
                    let args = call.args();
                    return match args.as_slice() {
                        [] => true,
                        [action] | [action, _] => action_like(*action),
                        _ => false,
                    };
                }
                let Some(receiver) = call.receiver() else { return false };
                at = unparen(receiver);
            }
            DOT_EXPR => {
                let Some(receiver) = at.first_child() else { return false };
                at = unparen(receiver);
            }
            _ => return false,
        }
    }
}

/// Whether an argument is an action: a string, or a constant named like one.
fn action_like(arg: SyntaxNode<'_>) -> bool {
    let arg = unparen(arg);
    if arg.kind() == STRING_TEMPLATE {
        return true;
    }
    let Some(last) = arg.last_token() else { return false };
    let name = token_text(last);
    matches!(arg.kind(), NAME_REF | DOT_EXPR)
        && name.contains("ACTION")
        && name.chars().all(|c| c.is_ascii_uppercase() || c == '_' || c.is_ascii_digit())
}

/// Whether an expression makes an intent with a class, or applies a target to one.
fn targets(expr: SyntaxNode<'_>) -> bool {
    std::iter::once(expr).chain(expr.descendants()).any(|n| match n.kind() {
        CALLABLE_REF => n.last_token().is_some_and(|t| matches!(token_text(t), "class" | "java")),
        DOT_EXPR => {
            n.last_token().is_some_and(|t| matches!(token_text(t), "java" | "javaClass"))
                || n.last_token().is_some_and(|t| TARGETING.contains(&token_text(t)))
        }
        CALL_EXPR => Call::of(n).and_then(Call::name).is_some_and(|name| TARGETING.contains(&name)),
        NAME_REF => TARGETING.contains(&text(n)),
        _ => false,
    })
}
