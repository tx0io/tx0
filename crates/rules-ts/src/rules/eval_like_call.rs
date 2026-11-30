use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{CALL_EXPR, NEW_EXPR};

use super::info;
use crate::fixed::{Sink, is_fixed};
use crate::scope::Scopes;
use crate::syntax::{arguments, callee, constant, recovered, unparen};

/// `eval(code)`, `new Function("a", body)`, `setTimeout("refresh()", 100)`: these run a
/// string as code. Whoever controls any part of the string controls what runs, with all
/// the rights of the program, and the code cannot be checked, optimized or bundled ahead.
///
/// Reported are calls of the global `eval`, `Function` with or without `new`, and
/// `setTimeout` and `setInterval` whose first argument is a string or template rather than
/// a function. Code made only of literals and numbers is left alone: nothing from outside
/// reaches it.
pub(crate) struct EvalLikeCall(RuleInfo);

impl EvalLikeCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "eval-like-call",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-95"],
            "a string is run as code with `eval`, `Function` or a timer",
        ))
    }
}

impl Default for EvalLikeCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EvalLikeCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["eval", "Function", "setTimeout", "setInterval"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Each of the globals is spelled out where it is called.
        let text = cx.text();
        if !text.contains("eval")
            && !text.contains("Function")
            && !text.contains("setTimeout")
            && !text.contains("setInterval")
        {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(NEW_EXPR)) {
            let Some(target) = callee(call) else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = scopes.global(target) else { continue };
            let fixed_code = || arguments(call).iter().all(|a| is_fixed(scopes, *a, Sink::Code));
            let message = match name {
                "eval" if call.kind() == CALL_EXPR && !fixed_code() => "`eval` runs a string as code",
                "Function" if !fixed_code() => "`Function` builds a function from strings of code",
                "setTimeout" | "setInterval" => {
                    let first = arguments(call).first().map(|a| unparen(*a));
                    let string = first.is_some_and(|a| {
                        a.kind() == tx0_ts::kind::TEMPLATE_EXPR
                            || matches!(constant(a), Some(crate::syntax::Constant::String(_)))
                    });
                    if !string || first.is_some_and(|a| is_fixed(scopes, a, Sink::Code)) {
                        continue;
                    }
                    "a timer given a string runs it as code"
                }
                _ => continue,
            };
            if recovered(call) {
                continue;
            }
            cx.report(call, message).note("pass a function instead of a string of code").emit();
        }
    }
}
