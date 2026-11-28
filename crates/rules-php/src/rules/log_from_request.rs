use tx0_rule::Context;

use super::report_input;
use crate::syntax::{call_args, calls, method_calls, plain_name, variable_name};

rule! {
    /// `error_log('login failed for ' . $_POST['user'])`: input written to a log as it is
    /// can contain line breaks that forge further entries, or control characters that
    /// the tool reading the log interprets. `error_log`, `syslog`, and the methods of
    /// loggers named `$logger` or `$log` and of Laravel's `Log` are checked; strip line
    /// breaks or log the value as context data.
    LogFromRequest,
    "log-from-request",
    Recommended,
    Warning,
    ["security", "cwe-117"],
    "request input is written to a log as it is",
}

const LEVELS: [&str; 9] =
    ["emergency", "alert", "critical", "error", "warning", "notice", "info", "debug", "log"];

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("log") && !cx.text().contains("Log") {
        return;
    }
    let mut sinks = Vec::new();
    for call in calls(cx) {
        match call.name() {
            "error_log" => sinks.extend(call.arg(0).map(|a| (call.node, a))),
            "syslog" => sinks.extend(call.arg(1).map(|a| (call.node, a))),
            _ => {}
        }
    }
    for (call, name) in method_calls(cx) {
        if !LEVELS.contains(&name.as_str()) {
            continue;
        }
        let receiver = call.first_child();
        let logger = receiver.and_then(variable_name).is_some_and(|v| matches!(v, "logger" | "log"))
            || receiver.and_then(plain_name).is_some_and(|n| n == "log")
            || receiver.is_some_and(|r| r.text().ends_with(b"->logger"));
        if logger {
            sinks.extend(call_args(call).next().map(|a| (call, a)));
        }
    }
    for (call, arg) in sinks {
        report_input(cx, call, arg, "the log", "remove line breaks, or pass the value as context data");
    }
}
