use tx0_c::kind::{COMPOUND_STMT, ELSE_KW, FALSE_KW, IF_STMT, LITERAL, RETURN_STMT, TRUE_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// `if (n > max) return true; else return false;`: the condition already is the value to
/// return, and `return n > max;` says so in one line.
///
/// The branches must return the literals `true` and `false`; the `else` may also be the
/// statement right after the `if`.
pub(crate) struct BooleanReturnedThroughIf(RuleInfo);

impl BooleanReturnedThroughIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-returned-through-if",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` returns `true` in one branch and `false` in the other, where returning the condition says the same",
        ))
    }
}

impl Default for BooleanReturnedThroughIf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanReturnedThroughIf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx.nodes_of(IF_STMT).collect();
        for stmt in found {
            let parts: Vec<SyntaxNode<'_>> = stmt.children().collect();
            let (then, otherwise) = if stmt.child_token(ELSE_KW).is_some() {
                match parts.as_slice() {
                    [_, then, otherwise] => (*then, Some(*otherwise)),
                    _ => continue,
                }
            } else {
                match parts.as_slice() {
                    [_, then] => (*then, stmt.next_sibling()),
                    _ => continue,
                }
            };
            let (Some(first), Some(second)) = (returned(then), otherwise.and_then(returned)) else {
                continue;
            };
            if first == second || crate::syntax::has_directive(stmt) {
                continue;
            }
            let negated = if first { "" } else { "!" };
            let Some(keyword) = stmt.first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(stmt),
                format!("this `if` returns its own condition; `return {negated}(condition);` says the same"),
            )
            .emit();
        }
    }
}

/// The literal a statement returns, `true` or `false`, alone or as the only statement of
/// a block.
fn returned(stmt: SyntaxNode<'_>) -> Option<bool> {
    let stmt = if stmt.kind() == COMPOUND_STMT {
        let mut children = stmt.children();
        let only = children.next()?;
        if children.next().is_some() {
            return None;
        }
        only
    } else {
        stmt
    };
    if stmt.kind() != RETURN_STMT {
        return None;
    }
    let value = stmt.first_child().filter(|v| v.kind() == LITERAL)?;
    match value.first_token()?.kind() {
        k if k == TRUE_KW => Some(true),
        k if k == FALSE_KW => Some(false),
        _ => None,
    }
}
