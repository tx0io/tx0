use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BREAK_STMT, COMPOUND_STMT, CONTINUE_STMT, ELSE_KW, GOTO_STMT, IF_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;

/// `if (err) return err; else { ... }`: the first branch never falls through, so the
/// `else` only adds a level of nesting; the code after the `if` can stand on its own.
/// Chains of `else if` are left alone.
pub(crate) struct ElseAfterJump(RuleInfo);

impl ElseAfterJump {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-after-jump",
            Tier::All,
            Level::Warning,
            &["style"],
            "an `else` follows a branch that always returns or jumps",
        ))
    }
}

impl Default for ElseAfterJump {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseAfterJump {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(else_kw) = stmt.child_token(ELSE_KW) else { continue };
            // In `if constexpr`, the `else` keeps the other branch from being instantiated.
            if stmt.child_token(tx0_cpp::kind::CONSTEXPR_KW).is_some() {
                continue;
            }
            let parts: Vec<_> = stmt.children().collect();
            let [_, then, otherwise] = parts.as_slice() else { continue };
            if otherwise.kind() == IF_STMT || stmt.parent().is_some_and(|p| p.kind() == IF_STMT) {
                continue;
            }
            let last = if then.kind() == COMPOUND_STMT { then.children().last() } else { Some(*then) };
            let jumps =
                last.is_some_and(|l| [RETURN_STMT, BREAK_STMT, CONTINUE_STMT, GOTO_STMT].contains(&l.kind()));
            if !jumps || !as_written(&scopes, stmt) {
                continue;
            }
            let range = else_kw.text_range();
            let symbol = crate::symbol(stmt);
            let _ = otherwise;
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                symbol,
                "this `else` follows a branch that always leaves",
            )
            .emit();
        }
    }
}
