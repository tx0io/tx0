use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `NullPointerException`, `ClassCastException`, `IndexOutOfBoundsException` and
/// `ConcurrentModificationException` say that the code is wrong, not that the world is.
/// Catching them hides the bug; checking for the condition before it happens fixes it.
pub(crate) struct CatchProgrammingError(RuleInfo);

impl CatchProgrammingError {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-programming-error",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `catch` catches an exception that signals a bug, such as `NullPointerException`",
        ))
    }
}

impl Default for CatchProgrammingError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchProgrammingError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some((ty, name)) = caught_type(clause) else { continue };
            if !PROGRAMMING_ERRORS.contains(&name) {
                continue;
            }
            cx.report(ty, format!("catching `{name}` hides a bug instead of preventing it"))
                .note("check for the condition before it happens")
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

const PROGRAMMING_ERRORS: &[&str] = &[
    "NullPointerException",
    "KotlinNullPointerException",
    "ClassCastException",
    "IndexOutOfBoundsException",
    "ArrayIndexOutOfBoundsException",
    "StringIndexOutOfBoundsException",
    "ConcurrentModificationException",
    "IllegalMonitorStateException",
];
