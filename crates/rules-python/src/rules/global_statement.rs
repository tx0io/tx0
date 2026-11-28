use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{FUNCTION_DEF, GLOBAL_STMT, IDENT};
use tx0_rule::{Context, Rule, Triggers};

use crate::scope::{BindingKind, Scopes, Target};

use super::info;

/// A function that assigns module variables through `global` has effects that its callers
/// cannot see from its signature, and its results depend on the order of earlier calls.
/// Passing values in and out, or keeping the state in an object, makes the flow visible.
/// Reported are `global` statements in functions for names the function assigns.
pub(crate) struct GlobalStatement(RuleInfo);

impl GlobalStatement {
    pub(crate) fn new() -> Self {
        Self(info(
            "global-statement",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a function rebinds a module variable through `global`",
        ))
    }
}

impl Default for GlobalStatement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GlobalStatement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[GLOBAL_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for stmt in cx.nodes_of(GLOBAL_STMT) {
            if !stmt.ancestors().any(|a| a.kind() == FUNCTION_DEF) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let assigned = stmt.child_tokens().filter(|t| t.kind() == IDENT).any(|name| {
                let Target::Variable(var) = scopes.resolve_token(name) else { return false };
                scopes.bindings(var).any(|b| {
                    b.kind != BindingKind::Import
                        && stmt
                            .ancestors()
                            .any(|a| b.node.ancestors().any(|x| x == a) && a.kind() == FUNCTION_DEF)
                })
            });
            if assigned {
                let text = crate::syntax::one_line(cx, stmt);
                cx.report(stmt, format!("`{text}` lets this function rebind module state")).emit();
            }
        }
    }
}
