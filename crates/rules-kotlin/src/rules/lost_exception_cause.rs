use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `catch (e: IOException) { throw ConfigException("cannot read") }` loses the original
/// exception and its stack trace, which often hold the reason for the failure. Passing `e` as
/// the cause keeps it. Reported when the caught variable appears nowhere in the thrown
/// expression.
pub(crate) struct LostExceptionCause(RuleInfo);

impl LostExceptionCause {
    pub(crate) fn new() -> Self {
        Self(info(
            "lost-exception-cause",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a `catch` block throws a new exception without the caught one as its cause",
        ))
    }
}

impl Default for LostExceptionCause {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LostExceptionCause {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let Some(param) = clause.child(PARAM).and_then(|p| p.child(NAME)) else { continue };
            if param.text() == b"_" {
                continue;
            }
            let Some(block) = clause.child(BLOCK) else { continue };
            for throw in block.descendants().filter(|n| n.kind() == THROW_EXPR) {
                if throw
                    .ancestors()
                    .take_while(|a| a.id() != block.id())
                    .any(|a| matches!(a.kind(), LAMBDA_EXPR | FUN_DECL | CATCH_CLAUSE))
                {
                    continue;
                }
                let Some(call) = throw.first_child().map(unparen).and_then(Call::of) else { continue };
                if call.callee.kind() != NAME_REF
                    || !call.name().is_some_and(|n| n.ends_with("Exception") || n.ends_with("Error"))
                {
                    continue;
                }
                let mentions = throw.descendants().any(|n| n.kind() == NAME_REF && n.text() == param.text());
                if mentions {
                    continue;
                }
                cx.report(call.node, format!("the new exception drops the caught `{}`", text(param)))
                    .note("pass it as the cause")
                    .emit();
            }
        }
    }
}
