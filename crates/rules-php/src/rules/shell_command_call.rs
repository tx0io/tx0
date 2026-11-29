use tx0_rule::Context;

use crate::syntax::calls;

rule! {
    /// `exec(...)`, `system(...)`, `proc_open(...)`: running a shell command is where input
    /// becomes command injection, and the code depends on programs being installed on the
    /// server. Each use deserves a look at where its arguments come from; a PHP function
    /// or library often does the same without a shell.
    ShellCommandCall,
    "shell-command-call",
    Strict,
    Warning,
    ["security", "cwe-78"],
    "a shell command is run",
}

const SHELL: [&str; 7] = ["exec", "system", "passthru", "shell_exec", "proc_open", "popen", "pcntl_exec"];

fn check(cx: &mut Context<'_>) {
    if !SHELL.iter().any(|s| cx.text().contains(s)) {
        return;
    }
    let found: Vec<_> =
        calls(cx).filter(|c| SHELL.contains(&c.name())).map(|c| (c.node, c.name().to_owned())).collect();
    for (node, name) in found {
        cx.report(node, format!("`{name}` runs a shell command")).emit();
    }
}
