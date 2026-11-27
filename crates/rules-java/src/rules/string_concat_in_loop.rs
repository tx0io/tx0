use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::ASSIGN_EXPR;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{Scopes, VarKind};
use crate::syntax::{LOOPS, is_body, operation};
use crate::types::{STRING, variable_type};

/// `text += part` inside a loop copies the whole string built so far on every turn, so the
/// loop takes time that grows with the square of the result's length. A `StringBuilder`
/// appends in place.
///
/// Reported for `+=` on a local `String` variable declared outside the loop the assignment
/// is in.
pub(crate) struct StringConcatInLoop(RuleInfo);

impl StringConcatInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "quadratic-string-building",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a string is built with `+=` inside a loop",
        ))
    }
}

impl Default for StringConcatInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StringConcatInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "+=") else { continue };
            let Some(var) = scopes.variable_of(op.left).filter(|v| v.kind == VarKind::Local) else {
                continue;
            };
            if variable_type(&scopes, var) != Some(STRING) {
                continue;
            }
            let lp = assign.ancestors().take_while(|a| !is_body(*a)).find(|a| LOOPS.contains(&a.kind()));
            let Some(lp) = lp else { continue };
            let declared_inside = var.node.text_range().start >= lp.text_range().start
                && var.node.text_range().end <= lp.text_range().end;
            if !declared_inside {
                found.push((assign, String::from_utf8_lossy(var.name.text()).into_owned()));
            }
        }
        for (assign, name) in found {
            cx.report(assign, format!("`{name}` is extended with `+=` on every turn of the loop"))
                .note("a `StringBuilder` appends without copying what is there")
                .emit();
        }
    }
}
