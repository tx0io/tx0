use tx0_c::kind::{FOR_STMT, GT, GT_EQ, LT, LT_EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::{Direction, for_parts, macro_may_change, mirrored, stepped, text};
use super::{as_written, info};
use crate::facts::{address_taken, changes, function_of, refers_to};
use crate::scope::Scopes;
use crate::syntax::{may_vary, operation, unparen};
use crate::types::int_width;

/// `for (i = 0; i < n; i--)`: the counter moves away from the bound its condition tests,
/// so the loop runs until the counter overflows, which for a signed counter is undefined.
///
/// The counter must be a local variable or parameter of a signed integer type the file
/// declares, compared with `<`, `<=`, `>` or `>=`, and stepped with `++`, `--`, `+=` or
/// `-=` a positive literal; the body may not change it. Unsigned counters are left alone,
/// since counting down past zero to stop at a bound is a known idiom with them.
pub(crate) struct LoopCounterWrongDirection(RuleInfo);

impl LoopCounterWrongDirection {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-counter-wrong-direction",
            Tier::Default,
            Level::Warning,
            &["bug", "cwe-835"],
            "a `for` loop steps its counter away from the bound its condition tests",
        ))
    }
}

impl Default for LoopCounterWrongDirection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopCounterWrongDirection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(parts) = for_parts(stmt) else { continue };
            let (Some(condition), Some(step), Some(body)) = (parts.condition, parts.step, parts.body) else {
                continue;
            };
            let Some((decl, direction)) = stepped(&scopes, step) else { continue };
            let Some(op) = operation(unparen(condition)) else { continue };
            let (bound, kind) = if refers_to(&scopes, unparen(op.left), decl) {
                (op.right, op.op())
            } else if refers_to(&scopes, unparen(op.right), decl) {
                (op.left, mirrored(op.op()))
            } else {
                continue;
            };
            let wrong = match direction {
                Direction::Down => kind == LT || kind == LT_EQ,
                Direction::Up => kind == GT || kind == GT_EQ,
            };
            if !wrong || !int_width(&decl).is_some_and(|w| !w.unsigned && !w.plain_char) || may_vary(bound) {
                continue;
            }
            if crate::facts::mentions(&scopes, bound, decl)
                || changes(&scopes, body, decl)
                || macro_may_change(&scopes, body, decl)
            {
                continue;
            }
            let Some(function) = function_of(stmt) else { continue };
            if address_taken(&scopes, function, decl) || !as_written(&scopes, stmt) {
                continue;
            }
            let way = if direction == Direction::Down { "down" } else { "up" };
            cx.report(
                step,
                format!("`{}` counts {way}, away from the bound the condition tests", text(decl.name)),
            )
            .label(condition, "the condition")
            .emit();
        }
    }
}
