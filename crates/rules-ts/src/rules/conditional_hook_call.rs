use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARROW_FUNCTION, BLOCK, CALL_EXPR, CONDITIONAL_EXPR, DECLARATOR, FUNCTION_DECL, FUNCTION_EXPR, IF_STMT,
    NAME, NAME_REF, RETURN_STMT, SWITCH_STMT, TRY_STMT,
};

use super::info;
use crate::syntax::{FUNCTIONS, LOOPS, callee, member, operation, recovered, statements};

/// React identifies the state of each hook by the order of the hook calls in a render, so a
/// component or custom hook must call the same hooks in the same order every time. A hook
/// called inside an `if`, a loop, a `switch`, a `try`, a `?:` or after `&&` or `||`, or after
/// an early `return`, is skipped on some renders, and React mixes up the state of the hooks
/// after it or throws.
///
/// A hook is a call of a name, or of a member of `React`, that starts with `use` and a
/// capital letter. The enclosing function must be a component or hook: a function whose
/// name starts with a capital letter or with `use` and a capital letter, given by its
/// declaration or by the variable it initializes. Calls in nested functions are judged by
/// those functions.
pub(crate) struct ConditionalHookCall(RuleInfo);

impl ConditionalHookCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "conditional-hook-call",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a React hook is called only on some renders, behind a condition, loop or early return",
        ))
    }
}

impl Default for ConditionalHookCall {
    fn default() -> Self {
        Self::new()
    }
}

fn hook_name(name: &str) -> bool {
    name.strip_prefix("use").is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// The name of the hook a call calls, if it calls one.
fn hook(call: SyntaxNode<'_>) -> Option<String> {
    let target = callee(call)?;
    if !target.last_token().is_some_and(|t| t.text().starts_with(b"use")) {
        return None;
    }
    let name = if target.kind() == NAME_REF {
        String::from_utf8_lossy(target.text()).into_owned()
    } else {
        let (object, name) = member(target)?;
        (object.kind() == NAME_REF && object.text() == b"React").then(|| name.to_owned())?
    };
    hook_name(&name).then_some(name)
}

/// The name of a function: its own, or that of the variable it initializes.
fn function_name(function: SyntaxNode<'_>) -> Option<String> {
    if let Some(name) = function.child(NAME).filter(|_| function.kind() != ARROW_FUNCTION) {
        return Some(String::from_utf8_lossy(name.text()).into_owned());
    }
    let declarator = function.parent().filter(|p| p.kind() == DECLARATOR)?;
    let name = declarator.first_child().filter(|n| n.kind() == NAME)?;
    Some(String::from_utf8_lossy(name.text()).into_owned())
}

fn component_or_hook(function: SyntaxNode<'_>) -> bool {
    if ![FUNCTION_DECL, FUNCTION_EXPR, ARROW_FUNCTION].contains(&function.kind()) {
        return false;
    }
    function_name(function).is_some_and(|n| n.starts_with(|c: char| c.is_ascii_uppercase()) || hook_name(&n))
}

impl Rule for ConditionalHookCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["use"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::imports_module(cx, crate::syntax::react_module) {
            return;
        }
        if !cx.text().contains("use") {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(name) = hook(call) else { continue };
            let Some(function) = call.ancestors().find(|a| FUNCTIONS.contains(&a.kind())) else { continue };
            if !component_or_hook(function) || recovered(call) {
                continue;
            }
            let Some(reason) = conditional(call, function) else { continue };
            cx.report(call, format!("`{name}` is called {reason}, so it does not run on every render"))
                .emit();
        }
    }
}

/// Why a call inside `function` runs only on some calls of it, if it does.
fn conditional(call: SyntaxNode<'_>, function: SyntaxNode<'_>) -> Option<&'static str> {
    let mut child = call;
    for ancestor in call.ancestors().take_while(|a| *a != function) {
        let kind = ancestor.kind();
        if kind == IF_STMT && ancestor.first_child() != Some(child) {
            return Some("inside an `if`");
        }
        if LOOPS.contains(&kind) {
            return Some("inside a loop");
        }
        if kind == SWITCH_STMT && ancestor.first_child() != Some(child) {
            return Some("inside a `switch`");
        }
        if kind == TRY_STMT {
            return Some("inside a `try`");
        }
        if kind == CONDITIONAL_EXPR && ancestor.first_child() != Some(child) {
            return Some("in one branch of `?:`");
        }
        if operation(ancestor).is_some_and(|o| matches!(o.operator, "&&" | "||" | "??") && o.right == child) {
            return Some("on the right of a logical operator");
        }
        child = ancestor;
    }
    let body = function.child(BLOCK)?;
    let statement = std::iter::once(call).chain(call.ancestors()).find(|a| a.parent() == Some(body))?;
    let returns_before = statements(body).take_while(|s| *s != statement).any(|s| {
        s.descendants().any(|n| n.kind() == RETURN_STMT && !crate::syntax::in_nested_function(n, s))
    });
    returns_before.then_some("after an early `return`")
}
