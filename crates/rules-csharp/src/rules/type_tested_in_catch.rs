use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{CATCH_CLAUSE, CATCH_DECL, IF_STMT, IS_EXPR, NAME};
use tx0_rule::{Context, Rule};

use crate::syntax::unparen;

use super::info;

/// `catch (Exception e) { if (e is IOException) ... else throw; }` catches everything, then
/// sorts. A `catch (IOException)` clause, or a filter `when (e is IOException)`, leaves other
/// exceptions alone, keeps their stack unwound only once and states the intent. The rule
/// reports `is` tests of the caught variable directly inside the `catch` block.
pub(crate) struct TypeTestedInCatch(RuleInfo);

impl TypeTestedInCatch {
    pub(crate) fn new() -> Self {
        Self(info(
            "type-tested-in-catch",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `catch` tests the type of the caught exception with `is`, where a more specific `catch` or a filter would do",
        ))
    }
}

impl Default for TypeTestedInCatch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypeTestedInCatch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["catch"]) {
            return;
        }
        for catch in cx.nodes_of(CATCH_CLAUSE) {
            let Some(name) = catch.child(CATCH_DECL).and_then(|d| d.child(NAME)) else { continue };
            let Some(block) = catch.children().last() else { continue };
            for stmt in block.children().filter(|s| s.kind() == IF_STMT) {
                let Some(cond) = stmt.first_child().map(unparen) else { continue };
                if cond.kind() == IS_EXPR && cond.first_child().is_some_and(|v| v.text() == name.text()) {
                    cx.report(cond, "the caught exception is sorted by type inside the `catch`")
                        .note("use a separate `catch` or a `when` filter")
                        .emit();
                    break;
                }
            }
        }
    }
}
