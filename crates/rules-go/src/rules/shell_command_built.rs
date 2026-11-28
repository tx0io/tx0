use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::CALL_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, spreads};

/// `exec.Command("sh", "-c", "tar xf " + name)`: the shell interprets the whole string, so a
/// value that contains `;`, `$(...)`, quotes or spaces runs commands of its own choosing or
/// changes the arguments. Passing the program and each argument to `exec.Command`
/// separately needs no shell and no quoting.
///
/// The call must be `Command` or `CommandContext` of `os/exec`, resolved through the
/// imports, whose program is a constant naming a shell (`sh`, `bash`, `zsh`, `dash`, `ksh`,
/// `cmd`, `cmd.exe`, `powershell` or `pwsh`, with or without a directory), followed by
/// `-c`, `/c` or `-Command`, and whose command string is not a constant of the file.
pub(crate) struct ShellCommandBuilt(RuleInfo);

impl ShellCommandBuilt {
    pub(crate) fn new() -> Self {
        Self(info(
            "shell-command-built",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-78"],
            "a command line built at run time is handed to a shell",
        ))
    }
}

impl Default for ShellCommandBuilt {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShellCommandBuilt {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).imports(&["os/exec"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"os/exec") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            let skip = match called(&scopes, call) {
                Some((b"os/exec", b"Command")) => 0,
                Some((b"os/exec", b"CommandContext")) => 1,
                _ => continue,
            };
            if spreads(call) {
                continue;
            }
            let args = arguments(call);
            let [program, flag, script, ..] = args.get(skip..).unwrap_or_default() else { continue };
            let Some(program) = scopes.constant_string(*program) else { continue };
            let program = String::from_utf8_lossy(&program).to_ascii_lowercase();
            let base = program.rsplit(['/', '\\']).next().unwrap_or("");
            if !SHELLS.contains(&base) {
                continue;
            }
            let Some(flag) = scopes.constant_string(*flag) else { continue };
            if !matches!(&flag[..], b"-c" | b"/c" | b"/C" | b"-Command")
                || scopes.constant_string(*script).is_some()
            {
                continue;
            }
            cx.report(*script, format!("this command line is built at run time and run by `{base}`"))
                .note("pass the program and its arguments to `exec.Command` separately, without a shell")
                .emit();
        }
    }
}

/// Shells that run a command line given after `-c` or its equivalent.
const SHELLS: [&str; 10] =
    ["bash", "cmd", "cmd.exe", "dash", "ksh", "powershell", "powershell.exe", "pwsh", "sh", "zsh"];
