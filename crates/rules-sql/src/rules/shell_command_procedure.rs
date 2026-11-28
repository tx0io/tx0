use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXEC_STMT, OBJECT_NAME};

use super::info;
use crate::syntax::last_part;

/// `EXEC xp_cmdshell ...` runs an operating system command with the rights of the SQL
/// Server service, and `sp_configure 'xp_cmdshell', 1` turns that on for the whole
/// server. A command built from data is OS command injection; even a fixed one gives
/// anyone who can change the procedure a shell.
pub(crate) struct ShellCommandProcedure(RuleInfo);

impl ShellCommandProcedure {
    pub(crate) fn new() -> Self {
        Self(info(
            "shell-command-procedure",
            Tier::Recommended,
            Level::Error,
            &["security", "cwe-78"],
            "SQL Server runs or enables operating system commands through `xp_cmdshell`",
        ))
    }
}

impl Default for ShellCommandProcedure {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShellCommandProcedure {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for exec in cx.nodes_of(EXEC_STMT) {
            let Some(name) = exec.child(OBJECT_NAME).and_then(last_part) else { continue };
            let text = cx.text_of(exec).to_ascii_lowercase();
            if name == "xp_cmdshell" {
                super::report(cx, exec, "this runs an operating system command with the server's rights")
                    .emit();
            } else if name == "sp_configure" && text.contains("'xp_cmdshell'") && !text.contains(", 0") {
                super::report(cx, exec, "this enables operating system commands for the whole server").emit();
            }
        }
    }
}
