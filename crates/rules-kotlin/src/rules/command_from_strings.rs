use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `Runtime.getRuntime().exec("convert $input out.png")` or `ProcessBuilder("sh", "-c", "rm
/// $path")` lets a value with spaces, quotes or `;` change the command, so a crafted file name
/// runs other programs. Passing the program and each argument separately, without a shell,
/// keeps values as arguments.
pub(crate) struct CommandFromStrings(RuleInfo);

impl CommandFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-built-from-strings",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-78"],
            "a shell command is built from strings with values in them",
        ))
    }
}

impl Default for CommandFromStrings {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommandFromStrings {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let args = call.args();
            let built = match call.name() {
                Some("exec") => {
                    call.receiver().is_some_and(|r| text(r).contains("getRuntime"))
                        && args.first().is_some_and(|a| built_from_parts(*a))
                }
                Some("ProcessBuilder") => call.callee.kind() == NAME_REF && shell_command(&args),
                _ => false,
            };
            if !built {
                continue;
            }
            cx.report(node, "the command is built from strings with values in them")
                .note("pass the program and its arguments separately, without a shell")
                .emit();
        }
    }
}

/// `"sh", "-c", "... $value ..."` and the like.
fn shell_command(args: &[SyntaxNode<'_>]) -> bool {
    let [shell, flag, command, ..] = args else { return false };
    let shell = string_value(unparen(*shell)).unwrap_or("");
    let shell = shell.rsplit('/').next().unwrap_or(shell);
    matches!(shell, "sh" | "bash" | "zsh" | "cmd" | "cmd.exe")
        && matches!(string_value(unparen(*flag)), Some("-c" | "/c" | "/C"))
        && built_from_parts(*command)
}
