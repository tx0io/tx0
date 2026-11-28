use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `catch (e: Exception)` handles every failure the same way, including programming errors that
/// should surface. Naming the expected exceptions documents the failure modes and lets the
/// others reach a handler that knows them. Blocks that throw again are left alone.
pub(crate) struct CatchGenericException(RuleInfo);

impl CatchGenericException {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-generic-exception",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `catch` catches `Exception` or `RuntimeException` rather than the failures expected",
        ))
    }
}

impl Default for CatchGenericException {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchGenericException {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some((ty, name)) = caught_type(clause) else { continue };
            if !matches!(name, "Exception" | "RuntimeException") {
                continue;
            }
            if clause.child(BLOCK).is_some_and(|b| b.descendants().any(|n| n.kind() == THROW_EXPR)) {
                continue;
            }
            cx.report(ty, format!("catching `{name}` handles every failure the same way"))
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
