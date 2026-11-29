use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, RAISE_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `raise Exception("not found")`: callers can only catch such an error with `except
/// Exception`, which also catches every unrelated error. A specific builtin such as
/// `ValueError`, or a class of the project's own, lets them handle this case alone.
pub(crate) struct CatchAllErrorThrown(RuleInfo);

impl CatchAllErrorThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "catch-all-error-thrown",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`raise` throws the root class `Exception` or `BaseException` itself",
        ))
    }
}

impl Default for CatchAllErrorThrown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CatchAllErrorThrown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RAISE_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(RAISE_STMT) {
            let Some(raised) = stmt.first_child().map(unparen) else { continue };
            let class = if raised.kind() == CALL_EXPR { raised.first_child() } else { Some(raised) };
            let Some(class) = class.filter(|c| matches!(c.text(), b"Exception" | b"BaseException")) else {
                continue;
            };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(name) = scopes.builtin(class) else { continue };
            cx.report(
                class,
                format!("raising `{name}` itself leaves callers no way to catch only this error"),
            )
            .note("raise a more specific builtin, or a class of your own")
            .emit();
        }
    }
}
