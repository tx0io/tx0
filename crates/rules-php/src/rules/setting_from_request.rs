use tx0_rule::Context;

use super::report_input;
use crate::syntax::calls;

rule! {
    /// `ini_set($_GET['key'], $_GET['value'])` or `putenv('PATH=' . $_POST['p'])`: PHP
    /// settings and environment variables decide where files are included from, which
    /// programs run and how errors are shown, so a request that changes them takes over
    /// the process. `ini_set`, `ini_alter`, `putenv` and `set_include_path` are checked.
    SettingFromRequest,
    "setting-from-request",
    Default,
    Error,
    ["security", "cwe-15"],
    "a PHP setting or environment variable is set from request input",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("ini_") && !cx.text().contains("putenv") && !cx.text().contains("set_include_path")
    {
        return;
    }
    let sinks: Vec<_> = calls(cx)
        .filter(|c| matches!(c.name(), "ini_set" | "ini_alter" | "putenv" | "set_include_path"))
        .flat_map(|c| c.args().map(move |a| (c.node, a)).collect::<Vec<_>>())
        .collect();
    for (call, arg) in sinks {
        report_input(cx, call, arg, "the setting", "allow only fixed settings and values");
    }
}
