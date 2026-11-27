use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, CLASS_TYPE};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::{built_string, calls_named, news_of, receiver_is};
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `Runtime.getRuntime().exec("ping " + host)` builds a command line from a value. The
/// command line is split at spaces, and a shell started this way reads the whole string, so
/// a value with spaces or shell syntax in it adds arguments or commands of its own.
///
/// Reported are `Runtime.exec`, `new ProcessBuilder(...)` and `ProcessBuilder.command`
/// when an argument, or an element of the array or list passed, is a string built at run
/// time from a literal and a value that is not a constant.
pub(crate) struct CommandConcatenation(RuleInfo);

impl CommandConcatenation {
    pub(crate) fn new() -> Self {
        Self(info(
            "command-concatenation",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-78"],
            "an operating system command is built from strings and values",
        ))
    }
}

impl Default for CommandConcatenation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommandConcatenation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["exec", "command"]) {
            let runtime = call.named("exec")
                && call.receiver.is_some_and(|r| {
                    Call::of(unparen(r))
                        .is_some_and(|c| c.named("getRuntime") && receiver_is(&scopes, &c, "Runtime"))
                });
            let builder = call.named("command")
                && call
                    .receiver
                    .is_some_and(|r| Call::of(unparen(r)).is_none() && is_builder_var(&scopes, r));
            if !(runtime || builder) {
                continue;
            }
            if let Some(part) = built_part(call.args) {
                found.push((node, part));
            }
        }
        for expr in news_of(cx, &["ProcessBuilder"]) {
            let class = expr.child(CLASS_TYPE).and_then(tx0_syntax::SyntaxNode::last_token);
            if class.is_none_or(|c| c.text() != b"ProcessBuilder") {
                continue;
            }
            if let Some(part) = expr.child(ARG_LIST).and_then(built_part) {
                found.push((expr, part));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, part) in found {
            cx.report(node, "a command is built from strings and values")
                .label(part, "built here")
                .note("passing the program and each argument as separate strings, without a shell, keeps a value one argument")
                .emit();
        }
    }
}

fn is_builder_var(scopes: &Scopes<'_>, receiver: SyntaxNode<'_>) -> bool {
    scopes.variable_of(receiver).and_then(|v| v.ty).is_some_and(|t| {
        t.kind() == CLASS_TYPE && t.last_token().is_some_and(|n| n.text() == b"ProcessBuilder")
    })
}

/// The first string built at run time among the arguments, looking into array initializers
/// and the arguments of `List.of` and `Arrays.asList`.
fn built_part(args: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    for arg in args.children() {
        let arg = unparen(arg);
        if built_string(arg) {
            return Some(arg);
        }
        let nested = arg
            .descendants()
            .filter(|d| d.kind() == tx0_java::kind::ARRAY_INIT || d.kind() == ARG_LIST)
            .flat_map(tx0_syntax::SyntaxNode::children)
            .find(|e| built_string(*e));
        let collection = arg.kind() == tx0_java::kind::NEW_ARRAY_EXPR
            || Call::of(arg).is_some_and(|c| c.named("of") || c.named("asList"));
        if collection && nested.is_some() {
            return nested;
        }
    }
    None
}
