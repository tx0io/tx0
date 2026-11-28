use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `catch (t: Throwable)` also catches `OutOfMemoryError`, `StackOverflowError` and other
/// errors that leave the program in a state it cannot recover from, and on the JVM hides them
/// behind normal handling. Catching the exceptions the code expects says what is handled.
/// Blocks that throw again are left alone, as they only observe the failure.
pub(crate) struct CatchThrowable(RuleInfo);

impl CatchThrowable {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-throwable",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `catch` catches `Throwable` or `Error`, which includes failures the program cannot handle",
        ))
    }
}

impl Default for CatchThrowable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchThrowable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some((ty, name)) = caught_type(clause) else { continue };
            if !matches!(name, "Throwable" | "Error") {
                continue;
            }
            if clause.child(BLOCK).is_some_and(|b| b.descendants().any(|n| n.kind() == THROW_EXPR)) {
                continue;
            }
            cx.report(ty, format!("catching `{name}` also catches errors the program cannot recover from"))
                .note("catch the exceptions the code expects")
                .emit();
        }
    }
}

/// The name of the exception type a `catch` clause catches.
fn caught_type(clause: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &str)> {
    let param = clause.child(PARAM)?;
    let ty = declared_type(param)?;
    Some((ty, type_name(ty)?))
}
