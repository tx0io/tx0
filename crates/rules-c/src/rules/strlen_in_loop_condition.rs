use tx0_c::kind::FOR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::changes;
use crate::scope::Scopes;
use crate::syntax::{Call, unparen};

/// `for (i = 0; i < strlen(s); i++)`: `strlen` walks the whole string on every step, so the
/// loop takes time quadratic in the length. Computing the length once before the loop is
/// the same when the body does not change the string.
///
/// The string must be a variable the file declares that the body does not assign; writes
/// through it are not looked at.
pub(crate) struct StrlenInLoopCondition(RuleInfo);

impl StrlenInLoopCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "strlen-in-loop-condition",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "the condition of a loop calls `strlen` on a string the loop does not change, once per step",
        ))
    }
}

impl Default for StrlenInLoopCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StrlenInLoopCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"strlen") {
            return;
        }
        for stmt in cx.nodes_of(FOR_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            if parts.len() < 3 {
                continue;
            }
            let body = parts[parts.len() - 1];
            let condition = parts[parts.len() - 3];
            let Some(call) = condition.descendants().filter_map(Call::of).find(|c| c.name() == b"strlen")
            else {
                continue;
            };
            let Some(arg) = call.arguments().and_then(|a| a.first().copied()) else { continue };
            let Some(decl) = scopes.decl_of(unparen(arg)) else { continue };
            let written = body.descendants().any(|n| {
                Call::of(n).is_some_and(|c| {
                    c.arguments()
                        .and_then(|a| a.first().copied())
                        .is_some_and(|a| scopes.decl_of(a) == Some(decl))
                })
            });
            if changes(&scopes, body, decl) || written || !as_written(&scopes, stmt) {
                continue;
            }
            cx.report(call.node, "`strlen` runs on every step of the loop")
                .note("compute the length once before the loop")
                .emit();
        }
    }
}
