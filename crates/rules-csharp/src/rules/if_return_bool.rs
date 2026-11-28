use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{BLOCK, ELSE_KW, IF_STMT, RETURN_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::syntax::{bool_value, report_token};

use super::info;

/// `if (ready) return true; else return false;`, and the same with the `else` left out and
/// the second `return` following the `if`, says `return ready;` in four lines.
pub(crate) struct IfReturnBool(RuleInfo);

impl IfReturnBool {
    pub(crate) fn new() -> Self {
        Self(info(
            "if-return-bool",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an `if` returns `true` in one branch and `false` in the other, which is returning its condition",
        ))
    }
}

impl Default for IfReturnBool {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IfReturnBool {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["return true", "return false"]) {
            return;
        }
        for stmt in cx.nodes_of(IF_STMT) {
            let mut parts = stmt.children().skip(1);
            let Some(then) = parts.next() else { continue };
            let other = if stmt.child_tokens().any(|t| t.kind() == ELSE_KW) {
                parts.next()
            } else {
                stmt.next_sibling().filter(|_| stmt.parent().is_some_and(|p| p.kind() == BLOCK))
            };
            let (Some(a), Some(b)) = (returned(then), other.and_then(returned)) else { continue };
            if a != b {
                let Some(keyword) = stmt.first_token() else { continue };
                report_token(cx, keyword, stmt, "this `if` returns `true` or `false` by its condition")
                    .note("return the condition itself")
                    .emit();
            }
        }
    }
}

/// The boolean literal a statement returns, alone or as the only statement of a block.
fn returned(stmt: SyntaxNode<'_>) -> Option<bool> {
    let stmt = if stmt.kind() == BLOCK {
        let mut inner = stmt.children();
        let (Some(only), None) = (inner.next(), inner.next()) else { return None };
        only
    } else {
        stmt
    };
    if stmt.kind() != RETURN_STMT {
        return None;
    }
    bool_value(stmt.first_child()?)
}
