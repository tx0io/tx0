use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::ARG_LIST;

use super::support::{calls_named, news_of, string_value};

/// `Runtime.getRuntime().exec("convert ...")` and `new ProcessBuilder("git", ...)` start
/// whatever program of that name comes first in the directories of `PATH`. Whoever can
/// change `PATH`, or write to one of its directories, decides what runs (CWE-426).
/// An absolute path names the program meant.
///
/// Reported is a string literal given as the command to `exec` or as the first argument of
/// `new ProcessBuilder`, when its program has no directory.
pub(crate) struct CommandPathLookup(RuleInfo);

impl CommandPathLookup {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-path-lookup",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-426"],
            "an operating system command is started by a bare name, found through the PATH",
        ))
    }
}

impl Default for CommandPathLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommandPathLookup {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, tx0_java::kind::NEW_EXPR])
            .tokens(&["exec", "ProcessBuilder"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        let bare = |text: &str| {
            let program = text.split_whitespace().next().unwrap_or("");
            !program.is_empty() && !program.contains('/') && !program.contains('\\')
        };
        for (_, call) in calls_named(cx, &["exec"]) {
            let Some(arg) = call.arguments().next() else { continue };
            let runtime = call.receiver.is_some_and(|r| r.text().ends_with(b"getRuntime()"));
            if runtime && string_value(arg).is_some_and(|t| bare(&t)) {
                found.push((arg, "this program is found through `PATH`, which others may control"));
            }
        }
        for new in news_of(cx, &["ProcessBuilder"]) {
            let Some(arg) = new.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child) else {
                continue;
            };
            if string_value(arg).is_some_and(|t| bare(&t)) {
                found.push((arg, "this program is found through `PATH`, which others may control"));
            }
        }
        found.sort_by_key(|(n, _)| n.id());
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
