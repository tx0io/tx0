use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{INTERPOLATED_STRING, INTERPOLATION, LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{calls_named, operation, unparen};

/// `Process.Start("cmd", "/c del " + path)` passes whatever `path` contains to the command
/// interpreter: a value from outside can add commands of its own. Passing arguments one by
/// one through `ProcessStartInfo.ArgumentList` keeps them apart.
pub(crate) struct CommandFromStrings(RuleInfo);

impl CommandFromStrings {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-from-strings",
            Tier::Strict,
            Level::Warning,
            &["security", "cwe-78"],
            "a process is started with a command line built from strings",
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
        for call in calls_named(cx, &["Start"]) {
            if !call.receiver_is(&["Process", "System.Diagnostics.Process"]) {
                continue;
            }
            if let Some(arg) = call.arguments().find(|a| built(*a)) {
                cx.report(arg, "the command line is built from strings")
                    .note("pass arguments one by one with `ArgumentList`")
                    .emit();
            }
        }
    }
}

/// Whether an expression concatenates or interpolates a value that is not a literal.
fn built(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == INTERPOLATED_STRING {
        return expr.children().any(|c| c.kind() == INTERPOLATION);
    }
    operation(expr).is_some_and(|o| {
        o.operator == "+" && (unparen(o.left).kind() != LITERAL || unparen(o.right).kind() != LITERAL)
    })
}
