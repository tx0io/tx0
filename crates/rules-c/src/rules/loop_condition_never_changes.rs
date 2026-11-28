use tx0_c::kind::{
    ASM_STMT, BREAK_STMT, CALL_EXPR, DO_STMT, FOR_STMT, GOTO_STMT, NAME_REF, RETURN_STMT, STMT_EXPR,
    WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::facts::{address_taken, changes, function_of};
use crate::scope::{DeclKind, Scopes};
use crate::types::decl_type;

/// `while (left > 0) { total += step; }` with nothing in the body that changes `left`:
/// once the condition holds, it holds forever, and the loop never ends. Usually the
/// update was forgotten or changes another variable.
///
/// The condition must test local variables or parameters only, without calls, whose
/// address is never taken in the function; the body must not change them, call a
/// function with their address, or leave the loop with `break`, `return`, `goto` or a
/// call.
pub(crate) struct LoopConditionNeverChanges(RuleInfo);

impl LoopConditionNeverChanges {
    pub(crate) fn new() -> Self {
        Self(info(
            "loop-condition-never-changes",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-835"],
            "the variables a loop's condition tests never change in the loop, which has no other way out",
        ))
    }
}

impl Default for LoopConditionNeverChanges {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LoopConditionNeverChanges {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut loops: Vec<SyntaxNode<'_>> = cx.nodes_of(WHILE_STMT).collect();
        loops.extend(cx.nodes_of(DO_STMT));
        loops.sort_by_key(|l| l.text_range().start);
        for stmt in loops {
            let (condition, body) = if stmt.kind() == WHILE_STMT {
                (stmt.first_child(), stmt.children().last())
            } else {
                (stmt.children().last(), stmt.first_child())
            };
            let (Some(condition), Some(body)) = (condition, body) else { continue };
            if condition == body
                || crate::facts::constant(condition).is_some()
                || crate::syntax::may_vary(condition)
            {
                continue;
            }
            let names: Vec<SyntaxNode<'_>> = std::iter::once(condition)
                .chain(condition.descendants())
                .filter(|n| n.kind() == NAME_REF)
                .collect();
            if names.is_empty() {
                continue;
            }
            let Some(function) = function_of(stmt) else { continue };
            let mut fixed = true;
            for name in &names {
                let Some(decl) = scopes.decl_of(*name) else {
                    fixed = false;
                    break;
                };
                let local = matches!(decl.kind, DeclKind::Local | DeclKind::Parameter)
                    && decl_type(&scopes, &decl).is_some_and(|t| !t.is_volatile() && t.derived.is_empty());
                if !local || changes(&scopes, body, decl) || address_taken(&scopes, function, decl) {
                    fixed = false;
                    break;
                }
            }
            if !fixed || !as_written(&scopes, stmt) || crate::syntax::has_directive(stmt) {
                continue;
            }
            let leaves = body.descendants().any(|n| {
                [BREAK_STMT, RETURN_STMT, GOTO_STMT, CALL_EXPR, ASM_STMT, STMT_EXPR].contains(&n.kind())
                    || n.kind() == tx0_c::kind::MACRO_STMT
            }) || body.descendants().any(|n| n.kind() == FOR_STMT);
            if leaves {
                continue;
            }
            cx.report(
                condition,
                "nothing in the loop changes what this condition tests, so it never ends once entered",
            )
            .emit();
        }
    }
}
