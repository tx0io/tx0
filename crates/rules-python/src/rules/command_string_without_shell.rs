use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::api::{Args, Keyword, calls_named, keyword_constant};
use crate::syntax::{string_value, unparen};

/// `subprocess.run("git status")`: without `shell=True`, a string is the name of the
/// program to run, spaces included, so this looks for a program called `git status` and
/// fails with `FileNotFoundError` on POSIX systems. A list, `["git", "status"]`, passes
/// the words as arguments.
///
/// Reported are string literals with a space given as the command to the functions of
/// `subprocess` that run a program, when `shell` is not given or is `False`.
pub(crate) struct CommandStringWithoutShell(RuleInfo);

impl CommandStringWithoutShell {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-string-without-shell",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`subprocess` gets a command line as one string without `shell=True`",
        ))
    }
}

impl Default for CommandStringWithoutShell {
    fn default() -> Self {
        Self::new()
    }
}

const FUNCTIONS: &[&str] = &[
    "subprocess.run",
    "subprocess.call",
    "subprocess.check_call",
    "subprocess.check_output",
    "subprocess.Popen",
];

impl Rule for CommandStringWithoutShell {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for (call, name) in calls_named(cx, &mut scopes, FUNCTIONS) {
            let Some(args) = Args::of(call) else { continue };
            if args.unpacked {
                continue;
            }
            if args.keyword("shell").is_some_and(|s| keyword_constant(s) != Some(Keyword::False)) {
                continue;
            }
            // `executable=` names the program, and the string is then only its name.
            if args.keyword("executable").is_some() {
                continue;
            }
            let Some(command) = args.get(0, "args").map(unparen) else { continue };
            let Some(value) = string_value(command).filter(|v| !v.bytes) else { continue };
            let text = String::from_utf8_lossy(&value.value).into_owned();
            if !text.trim().contains(' ') {
                continue;
            }
            cx.report(command, format!("`{name}` takes this whole string as the name of the program to run"))
                .note("pass a list of arguments, or `shell=True` if a shell is meant")
                .emit();
        }
    }
}
