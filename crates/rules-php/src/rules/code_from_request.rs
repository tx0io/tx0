use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{CALL_EXPR, EVAL_EXPR};
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::{Call, calls};

/// `eval($_POST['code'])`, `call_user_func($_GET['action'])`, `$_GET['f']()`: code or a
/// function chosen by what the request sent lets the sender run code of their own.
/// `eval`, `assert`, `create_function`, the `call_user_func` family and calls through a
/// variable function name are checked.
pub(crate) struct CodeFromRequest(RuleInfo);

impl CodeFromRequest {
    pub(crate) fn new() -> Self {
        Self(info(
            "code-from-request",
            Tier::Default,
            Level::Error,
            &["security", "cwe-94"],
            "code or a function to call is taken from request input",
        ))
    }
}

const DYNAMIC: [&str; 5] =
    ["assert", "create_function", "call_user_func", "call_user_func_array", "forward_static_call"];

impl Rule for CodeFromRequest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut sinks: Vec<_> = calls(cx)
            .filter(|c| DYNAMIC.contains(&c.name()))
            .filter_map(|c| Some((c.node, c.arg(0)?)))
            .collect();
        for eval in cx.nodes_of(EVAL_EXPR) {
            if let Some(arg) = eval.first_child() {
                sinks.push((eval, arg));
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if Call::of(call).is_none()
                && let Some(callee) = call.first_child()
            {
                sinks.push((call, callee));
            }
        }
        for (sink, arg) in sinks {
            report_input(
                cx,
                sink,
                arg,
                "the code to run",
                "choose from a fixed list of allowed functions instead",
            );
        }
    }
}
