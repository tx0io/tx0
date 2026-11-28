use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, BREAK_STMT, CONTINUE_STMT, ELSE_KW, IF_STMT, RETURN_STMT, THROW_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::report_token;

use super::info;

/// When the `if` branch always leaves, the `else` adds a level of nesting for code that runs
/// anyway only when the condition is false. Writing that code after the `if` keeps the main
/// path at the left margin. `else if` chains are left alone.
pub(crate) struct ElseAfterReturn(RuleInfo);

impl ElseAfterReturn {
    pub(crate) fn new() -> Self {
        Self(info(
            "else-after-return",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `else` follows a branch that always leaves with `return`, `throw`, `break` or `continue`",
        ))
    }
}

impl Default for ElseAfterReturn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElseAfterReturn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["else"]) {
            return;
        }
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(else_kw) = stmt.child_tokens().find(|t| t.kind() == ELSE_KW) else { continue };
            let mut parts = stmt.children().skip(1);
            let (Some(then), Some(other)) = (parts.next(), parts.next()) else { continue };
            if other.kind() == IF_STMT {
                continue;
            }
            let last = if then.kind() == BLOCK { then.children().last() } else { Some(then) };
            if last.is_some_and(|s| [RETURN_STMT, THROW_STMT, BREAK_STMT, CONTINUE_STMT].contains(&s.kind()))
            {
                report_token(cx, else_kw, stmt, "this `else` follows a branch that always leaves").emit();
            }
        }
    }
}
