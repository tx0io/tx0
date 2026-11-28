use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{BLOCK, FALSE_KW, IF_STMT, LITERAL, RETURN_STMT, TRUE_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use super::support::has_comment;
use crate::syntax::unparen;

/// `if (valid) { return true; } else { return false; }` spends five lines on `return
/// valid;`. The same holds without the `else`, when `return false;` follows the `if`, and
/// for the opposite, which returns the negated condition.
///
/// The fix returns the condition, or its negation. It is unsafe because a condition of type
/// `Boolean` would then be returned as it is, `null` included, where the `if` unboxes it;
/// it is left out when comments would be lost.
pub(crate) struct BooleanReturnIf(RuleInfo);

impl BooleanReturnIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-return-if",
            Tier::Recommended,
            Level::Warning,
            &["style"],
            "an `if` returns `true` in one branch and `false` in the other instead of returning its condition",
        ))
    }
}

impl Default for BooleanReturnIf {
    fn default() -> Self {
        Self::new()
    }
}

/// The boolean literal a statement returns, through a block with one statement.
fn returned_bool(stmt: SyntaxNode<'_>) -> Option<bool> {
    let stmt = if stmt.kind() == BLOCK {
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
    let value = unparen(stmt.first_child()?);
    if value.kind() != LITERAL {
        return None;
    }
    match value.first_token()?.kind() {
        k if k == TRUE_KW => Some(true),
        k if k == FALSE_KW => Some(false),
        _ => None,
    }
}

impl Rule for BooleanReturnIf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for stmt in cx.nodes_of(IF_STMT) {
            let mut parts = stmt.children();
            let (Some(condition), Some(then)) = (parts.next(), parts.next()) else { continue };
            let Some(first) = returned_bool(then) else { continue };
            let (second, end) = if let Some(otherwise) = parts.next() {
                (otherwise, stmt)
            } else {
                let Some(next) =
                    stmt.next_sibling().filter(|_| stmt.parent().is_some_and(|p| p.kind() == BLOCK))
                else {
                    continue;
                };
                (next, next)
            };
            if returned_bool(second) != Some(!first) {
                continue;
            }
            let leading = end.first_token().is_some_and(|t| {
                t.leading_trivia().any(|p| matches!(p.class(), tx0_syntax::TriviaClass::Comment))
            });
            let lossless = !has_comment(stmt) && (end == stmt || (!has_comment(end) && !leading));
            found.push((stmt, condition, first, end, lossless));
        }
        for (stmt, condition, first, end, lossless) in found {
            let text = cx.text_of(condition).to_owned();
            let value = if first { text } else { format!("!({text})") };
            let report = cx.report(
                condition,
                format!("this `if` returns {first} and {}; `return {value};` says the same", !first),
            );
            if lossless {
                let span = Span::new(stmt.text_range().start, end.text_range().end);
                let edit = Edit { span, replacement: format!("return {value};") };
                report.fix(Applicability::Unsafe, "return the condition", vec![edit]).emit();
            } else {
                report.emit();
            }
        }
    }
}
