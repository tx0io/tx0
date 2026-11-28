use tx0_php::kind::SHELL_EXEC;
use tx0_rule::Context;

rule! {
    /// `` `ls -l` ``: backticks run a shell command, which is easy to miss when reading
    /// and easy to fill with interpolated values. PHP 8.5 deprecates the operator;
    /// `shell_exec` does the same with a visible name.
    BacktickShellOperator,
    "backtick-shell-operator",
    Recommended,
    Warning,
    ["maintainability", "security"],
    "a shell command is run with backticks",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains('`') {
        return;
    }
    let found: Vec<_> = cx.nodes_of(SHELL_EXEC).collect();
    for node in found {
        cx.report(node, "backticks run a shell command")
            .note("the operator is deprecated since PHP 8.5; call `shell_exec`")
            .emit();
    }
}
