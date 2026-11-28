use tx0_c::kind::FOR_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::{changes, name_of};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};
use crate::types::{Base, decl_type};

/// `for (x = 0.0; x < 1.0; x += 0.1)`: the steps are not exact in binary, so the counter
/// misses the bound by a little and the loop runs once more or less than it appears to.
/// Counting with an integer and computing the floating value from it is exact.
///
/// The condition must compare a variable the file declares as `float` or `double`, and the
/// step of the loop must change it.
pub(crate) struct FloatingLoopCounter(RuleInfo);

impl FloatingLoopCounter {
    pub(crate) fn new() -> Self {
        Self(info(
            "floating-loop-counter",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a loop counts with a floating variable, so rounding changes how often it runs",
        ))
    }
}

impl Default for FloatingLoopCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatingLoopCounter {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let parts: Vec<_> = stmt.children().collect();
            let Some(body) = parts.last() else { continue };
            let header: Vec<_> = parts[..parts.len() - 1].to_vec();
            let Some(step) = header.last().copied() else { continue };
            let Some(condition) = header.iter().rev().nth(1).copied() else { continue };
            let Some(op) = operation(unparen(condition)) else { continue };
            let Some(decl) = scopes.decl_of(op.left) else { continue };
            let floating =
                decl_type(&scopes, &decl).is_some_and(|t| t.derived.is_empty() && t.base == Base::Floating);
            if !floating || !changes(&scopes, step, decl) || step == *body || !as_written(&scopes, stmt) {
                continue;
            }
            let name = name_of(decl.name);
            cx.report(condition, format!("the loop counts with the floating variable `{name}`"))
                .note("count with an integer and compute the floating value from it")
                .emit();
        }
    }
}
