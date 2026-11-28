use tx0_c::kind::{
    ASM_STMT, BREAK_STMT, CALL_EXPR, FOR_STMT, GOTO_STMT, MACRO_STMT, RETURN_STMT, STMT_EXPR, WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;

/// `for (;;) { count++; }` or `while (1);`: nothing in the body can end the loop or wait,
/// so the thread spins at full speed forever. A deliberate halt usually waits for an
/// interrupt or calls a function that does not return.
pub(crate) struct EndlessLoopWithoutExit(RuleInfo);

impl EndlessLoopWithoutExit {
    pub(crate) fn new() -> Self {
        Self(info(
            "endless-loop-without-exit",
            Tier::Strict,
            Level::Warning,
            &["bug", "cwe-835"],
            "a loop without a condition has no `break`, `return`, `goto` or call in its body, so it spins forever",
        ))
    }
}

impl Default for EndlessLoopWithoutExit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EndlessLoopWithoutExit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut loops: Vec<SyntaxNode<'_>> = cx.nodes_of(FOR_STMT).collect();
        loops.extend(cx.nodes_of(WHILE_STMT));
        loops.sort_by_key(|l| l.text_range().start);
        for stmt in loops {
            let endless = if stmt.kind() == WHILE_STMT {
                stmt.first_child().and_then(crate::facts::constant).is_some_and(|v| v != 0)
            } else {
                // `for (;;)`: no node between the parentheses.
                stmt.elements()
                    .skip(2)
                    .take_while(|e| e.kind() != tx0_c::kind::R_PAREN)
                    .all(|e| e.kind() == tx0_c::kind::SEMICOLON)
            };
            let Some(body) = stmt.children().last() else { continue };
            if !endless || !as_written(&scopes, stmt) || crate::syntax::has_directive(stmt) {
                continue;
            }
            let exits = std::iter::once(body).chain(body.descendants()).any(|n| {
                [BREAK_STMT, RETURN_STMT, GOTO_STMT, CALL_EXPR, ASM_STMT, STMT_EXPR, MACRO_STMT]
                    .contains(&n.kind())
                    || (n.kind() == tx0_c::kind::NAME_REF
                        && crate::types::type_of(&scopes, n).is_none_or(|t| t.is_volatile()))
            });
            if exits {
                continue;
            }
            let Some(keyword) = stmt.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(stmt),
                "this loop has no way out and spins forever",
            )
            .emit();
        }
    }
}
