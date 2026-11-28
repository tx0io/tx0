use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, CLASS_TYPE, LITERAL, NEW_EXPR, TRUE_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::{constant_of, static_call};
use super::info;
use super::support::{initializer, news_of};
use crate::scope::Scopes;
use crate::syntax::{recovered, unparen};

/// An `ObjectOutputStream` writes a header when it is created, and an
/// `ObjectInputStream` expects exactly one header at the start. Opening a file in append
/// mode and wrapping it in a new `ObjectOutputStream` puts a second header in the middle
/// of the file, and reading back fails there with a `StreamCorruptedException`, as the
/// `java.io` serialization documentation implies.
///
/// Reported is an `ObjectOutputStream` created on `new FileOutputStream(file, true)` or on
/// `Files.newOutputStream` with `StandardOpenOption.APPEND`, directly or through a local
/// variable initialized with one.
pub(crate) struct AppendObjectStream(RuleInfo);

impl AppendObjectStream {
    pub(crate) fn new() -> Self {
        Self(info(
            "append-object-stream",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an ObjectOutputStream appends to a file, adding a second stream header that readers reject",
        ))
    }
}

impl Default for AppendObjectStream {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AppendObjectStream {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::NEW_EXPR]).tokens(&["ObjectOutputStream"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for new in news_of(cx, &["ObjectOutputStream"]) {
            let Some(arg) = new.child(ARG_LIST).and_then(tx0_syntax::SyntaxNode::first_child) else {
                continue;
            };
            let target = match scopes.variable_of(arg) {
                Some(var) if !var.kind.is_member() => initializer(var.node),
                _ => Some(arg),
            };
            if target.is_some_and(|t| appends(&scopes, t)) && !recovered(new) {
                found.push(new);
            }
        }
        for new in found {
            cx.report(new, "this stream appends to a file, so a second header lands in the middle of it")
                .note("an `ObjectInputStream` reads one header at the start and fails at the second")
                .emit();
        }
    }
}

/// Whether an expression opens a file for appending.
fn appends(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == NEW_EXPR {
        let file_stream = expr
            .child(CLASS_TYPE)
            .and_then(crate::decl::simple_name)
            .is_some_and(|n| n == b"FileOutputStream");
        let args: Vec<_> = expr.child(ARG_LIST).map(|a| a.children().collect()).unwrap_or_default();
        return file_stream
            && args.len() == 2
            && unparen(args[1]).kind() == LITERAL
            && unparen(args[1]).first_token().is_some_and(|t| t.kind() == TRUE_KW);
    }
    static_call(scopes, expr, "java.nio.file.Files", &["newOutputStream"])
        && crate::syntax::Call::of(expr).is_some_and(|c| {
            c.arguments().any(|a| {
                constant_of(scopes, a, "java.nio.file.StandardOpenOption").is_some_and(|n| n == b"APPEND")
            })
        })
}
