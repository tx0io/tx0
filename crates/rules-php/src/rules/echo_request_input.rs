use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ECHO_STMT, PRINT_EXPR};
use tx0_rule::{Context, Rule};

use super::{info, report_input};
use crate::syntax::calls;

/// `echo $_GET['name']` and `<?= $_POST['q'] ?>`: printing what the request sent without
/// escaping lets the sender put HTML and scripts into the page, which run in the browser
/// of whoever views it. `echo`, `print`, `<?=`, `printf` and `print_r` are checked; escape
/// with `htmlspecialchars` or the template's escaping function.
pub(crate) struct EchoRequestInput(RuleInfo);

impl EchoRequestInput {
    pub(crate) fn new() -> Self {
        Self(info(
            "echo-request-input",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-79"],
            "request input is printed into the page without escaping",
        ))
    }
}

impl Rule for EchoRequestInput {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut sinks = Vec::new();
        for stmt in cx.nodes_of(ECHO_STMT) {
            sinks.extend(stmt.children().map(|e| (stmt, e)));
        }
        for expr in cx.nodes_of(PRINT_EXPR) {
            sinks.extend(expr.first_child().map(|e| (expr, e)));
        }
        for call in calls(cx).filter(|c| matches!(c.name(), "printf" | "print_r" | "vprintf")) {
            if call.name() == "print_r" && call.arg_count() > 1 {
                continue;
            }
            sinks.extend(call.args().map(|a| (call.node, a)));
        }
        for (sink, expr) in sinks {
            report_input(cx, sink, expr, "the page", "escape it with `htmlspecialchars`");
        }
    }
}
