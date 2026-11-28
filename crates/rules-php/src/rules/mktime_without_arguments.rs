use tx0_diagnostics::Applicability;
use tx0_rule::{Context, replace};

use crate::syntax::calls;

rule! {
    /// `mktime()` without arguments: PHP 8 requires at least the hour, and the call throws
    /// an `ArgumentCountError`. Without arguments it meant the current time, which is
    /// `time()`; the fix writes that.
    MktimeWithoutArguments,
    "mktime-without-arguments",
    Default,
    Error,
    ["bug"],
    "`mktime` or `gmmktime` is called without arguments",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("mktime") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "mktime" | "gmmktime") && c.arg_count() == 0)
        .map(|c| (c.node, c.name().to_owned()))
        .collect();
    for (node, name) in found {
        cx.report(node, format!("`{name}()` without arguments fails on PHP 8"))
            .fix(Applicability::Safe, "use `time()`", vec![replace(node, "time()")])
            .emit();
    }
}
