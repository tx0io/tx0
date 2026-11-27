use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, CATCH_CLAUSE, CATCH_DECL, CATCH_FILTER, THROW_EXPR, THROW_STMT};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::{type_child, type_text};

/// `catch (Exception)` and a bare `catch` take every failure, out of memory and bugs
/// included, and the code continues as if they were expected. Catching the exceptions the
/// code can handle keeps the others visible. Handlers that rethrow, or throw a new exception,
/// are left alone.
pub(crate) struct GeneralCatch(RuleInfo);

impl GeneralCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "general-catch",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "every exception is caught and not thrown again",
        ))
    }
}

impl Default for GeneralCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GeneralCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(CATCH_CLAUSE) {
            let general = match clause.child(CATCH_DECL).and_then(type_child) {
                None => true,
                Some(ty) => matches!(type_text(ty).as_str(), "Exception" | "System.Exception" | "object"),
            };
            if !general || clause.child(CATCH_FILTER).is_some() {
                continue;
            }
            let Some(block) = clause.child(BLOCK) else { continue };
            if block.descendants().any(|n| n.kind() == THROW_STMT || n.kind() == THROW_EXPR) {
                continue;
            }
            let anchor = clause.child(CATCH_DECL).unwrap_or(clause);
            cx.report(anchor, "every exception is caught here and not thrown again").emit();
        }
    }
}
