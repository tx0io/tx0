use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CATCH_CLAUSE, INSTANCEOF_EXPR, PARAM};

use crate::scope::Scopes;

/// `catch (Exception e) { if (e instanceof IOException) ... }` does by hand what a
/// `catch (IOException e)` clause does, and the broad handler also catches exceptions it
/// then ignores. Separate `catch` clauses, or a multi-catch, say which exceptions are
/// handled.
///
/// Reported is an `instanceof` test of the parameter of the `catch` clause it is in.
pub(crate) struct InstanceofOnCaught(RuleInfo);

impl InstanceofOnCaught {
    pub(crate) fn new() -> Self {
        Self(info(
            "instanceof-on-caught",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a caught exception is tested with instanceof instead of being caught by its own type",
        ))
    }
}

impl Default for InstanceofOnCaught {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InstanceofOnCaught {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[INSTANCEOF_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for test in cx.nodes_of(INSTANCEOF_EXPR) {
            let Some(var) = test.first_child().and_then(|e| scopes.variable_of(e)) else { continue };
            if var.kind != crate::scope::VarKind::CatchParameter {
                continue;
            }
            let clause = var.node.parent().filter(|c| c.kind() == CATCH_CLAUSE && var.node.kind() == PARAM);
            let inside = clause.is_some_and(|c| {
                test.ancestors().any(|a| a == c)
                    && !test.ancestors().take_while(|a| *a != c).any(crate::syntax::is_body)
            });
            if inside {
                found.push((
                    test,
                    "this tests the type of the caught exception; a `catch` clause of that type does it",
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
