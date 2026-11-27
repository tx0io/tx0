use tx0_rule::Context;
use tx0_rust::kind::{ARRAY_EXPR, METHOD_CALL_EXPR, REF_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, MethodCall, string_literal, unparen};

declare! {
    /// `Command::new("sh").arg("-c").arg(format!("ls {dir}"))` hands a string built at run
    /// time to a shell, which interprets every quote, semicolon and `$(...)` in it: whoever
    /// controls part of the string can run any command (CWE-78). Passing the program and
    /// its arguments to `Command` directly needs no shell and no quoting.
    ShellCommandBuilt, "shell-command-built", Recommended, Warning, ["security", "cwe-78"],
    "a shell runs a command string that is not a literal"
}

const SHELLS: [&str; 10] =
    ["sh", "bash", "zsh", "dash", "ksh", "cmd", "cmd.exe", "powershell", "pwsh", "/bin/sh"];

/// The program of the `Command::new` at the root of a builder chain.
fn program(mut expr: SyntaxNode<'_>) -> Option<&str> {
    loop {
        if let Some(call) = MethodCall::of(expr) {
            expr = call.receiver;
            continue;
        }
        let call = Call::of(expr)?;
        if !call.path_ends_with(&["Command", "new"]) {
            return None;
        }
        return call.arguments().next().and_then(string_literal);
    }
}

/// The arguments a call of `arg` or `args` adds, as expressions.
fn added(call: MethodCall<'_>) -> Vec<SyntaxNode<'_>> {
    let Some(arg) = call.arguments().next().map(unparen) else { return Vec::new() };
    if call.named("arg") {
        return vec![arg];
    }
    let array = if arg.kind() == REF_EXPR { arg.first_child() } else { Some(arg) };
    match array {
        Some(a) if a.kind() == ARRAY_EXPR => a.children().collect(),
        _ => Vec::new(),
    }
}

impl ShellCommandBuilt {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            // The outermost call of each chain.
            if call.parent().is_some_and(|p| p.kind() == METHOD_CALL_EXPR) {
                continue;
            }
            let Some(shell) = program(call) else { continue };
            let shell_name = shell.rsplit('/').next().unwrap_or(shell);
            if !SHELLS.contains(&shell) && !SHELLS.contains(&shell_name) {
                continue;
            }
            // The arguments of the chain in order.
            let mut chain = Vec::new();
            let mut current = call;
            while let Some(c) = MethodCall::of(current) {
                if c.named("arg") || c.named("args") {
                    chain.push(c);
                }
                current = c.receiver;
            }
            chain.reverse();
            let args: Vec<SyntaxNode<'_>> = chain.into_iter().flat_map(added).collect();
            let Some(flag) =
                args.iter().position(|a| matches!(string_literal(*a), Some("-c" | "/C" | "/c" | "-Command")))
            else {
                continue;
            };
            if let Some(script) = args.get(flag + 1)
                && string_literal(*script).is_none()
            {
                cx.report(*script, format!("`{shell}` runs a command string built at run time"))
                    .note("run the program directly with `Command::new(program).args(...)`")
                    .emit();
            }
        }
    }
}
