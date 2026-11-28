use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{DECLARATOR, FOR_INIT, FOR_STMT, LOCAL_VAR_DECL};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{int_value, local_var};
use super::info;
use super::loop_condition_never_changes::condition;
use super::support::initializer;
use crate::scope::Scopes;
use crate::syntax::{one_line, operation, recovered, unparen};

/// `for (int i = 10; i < 5; i++)` never runs its body: the counter starts where the
/// condition is already false. Usually the bounds or the comparison were swapped.
///
/// Reported is a `for` loop that declares one counter with an integer literal and whose
/// condition compares that counter with an integer literal, when the comparison is false
/// for the starting value.
pub(crate) struct LoopNeverEntered(RuleInfo);

impl LoopNeverEntered {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-never-entered",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a for loop starts its counter where its condition is already false, so its body never runs",
        ))
    }
}

impl Default for LoopNeverEntered {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopNeverEntered {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(decl) = stmt.child(FOR_INIT).and_then(|i| i.child(LOCAL_VAR_DECL)) else { continue };
            let declarators: Vec<_> = decl.children().filter(|c| c.kind() == DECLARATOR).collect();
            let [declarator] = declarators.as_slice() else { continue };
            let Some(start) = initializer(*declarator).and_then(int_value) else { continue };
            let Some(test) = condition(stmt).map(unparen) else { continue };
            let Some(op) = operation(test) else { continue };
            let counter = |e| local_var(&scopes, e).is_some_and(|v| v.node == *declarator);
            let (operator, bound) = if counter(op.left) {
                (op.operator.to_owned(), op.right)
            } else if counter(op.right) {
                let flipped = match op.operator {
                    "<" => ">",
                    "<=" => ">=",
                    ">" => "<",
                    ">=" => "<=",
                    other => other,
                };
                (flipped.to_owned(), op.left)
            } else {
                continue;
            };
            let Some(bound) = int_value(bound) else { continue };
            let holds = match operator.as_str() {
                "<" => start < bound,
                "<=" => start <= bound,
                ">" => start > bound,
                ">=" => start >= bound,
                "==" => start == bound,
                "!=" => start != bound,
                _ => continue,
            };
            if !holds && !recovered(stmt) {
                found.push(test);
            }
        }
        for test in found {
            let text = one_line(cx, test);
            cx.report(test, format!("`{text}` is false for the starting value, so the loop body never runs"))
                .emit();
        }
    }
}
