use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, CLASS_DEF, FUNCTION_DEF, LAMBDA_EXPR, RAISE_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::defs::is_generator;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `raise StopIteration` in a generator: since Python 3.7 a `StopIteration` that leaves a
/// generator's frame is turned into `RuntimeError`, so it no longer ends the iteration
/// quietly. `return` ends a generator.
pub(crate) struct StopIterationInGenerator(RuleInfo);

impl StopIterationInGenerator {
    pub(crate) fn new() -> Self {
        Self(info(
            "stop-iteration-in-generator",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a generator raises `StopIteration`, which Python turns into `RuntimeError`",
        ))
    }
}

impl Default for StopIterationInGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StopIterationInGenerator {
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
            let Some(class) = class.filter(|c| c.text() == b"StopIteration") else { continue };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if scopes.builtin(class) != Some("StopIteration") {
                continue;
            }
            let def = stmt.ancestors().find(|a| [FUNCTION_DEF, CLASS_DEF, LAMBDA_EXPR].contains(&a.kind()));
            if !def.is_some_and(|d| d.kind() == FUNCTION_DEF && is_generator(d)) {
                continue;
            }
            cx.report(stmt, "`StopIteration` raised in a generator becomes `RuntimeError`")
                .note("use `return` to end the generator")
                .emit();
        }
    }
}
