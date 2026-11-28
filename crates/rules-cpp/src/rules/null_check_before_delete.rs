use tx0_cpp::kind::{COMPOUND_STMT, DELETE_EXPR, ELSE_KW, EXPR_STMT, IF_STMT};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `delete p` and `delete[] p` do nothing for a null pointer, so `if (p) delete p;` tests for
/// nothing. The fix keeps the `delete` alone.
pub(crate) struct NullCheckBeforeDelete(RuleInfo);

impl NullCheckBeforeDelete {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-check-before-delete",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a pointer is tested for null before `delete`, which accepts null already",
        ))
    }
}

impl Default for NullCheckBeforeDelete {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullCheckBeforeDelete {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("delete") {
            return;
        }
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(IF_STMT) {
            if statement.child_token(ELSE_KW).is_some() {
                continue;
            }
            let children: Vec<_> = statement.children().collect();
            let [condition, body] = children.as_slice() else { continue };
            let inner = if body.kind() == COMPOUND_STMT {
                let statements: Vec<_> = body.children().collect();
                match statements.as_slice() {
                    [only] => *only,
                    _ => continue,
                }
            } else {
                *body
            };
            let Some(delete) =
                inner.first_child().filter(|d| inner.kind() == EXPR_STMT && d.kind() == DELETE_EXPR)
            else {
                continue;
            };
            let Some(tested) = super::null_tested(&scopes, *condition, false) else { continue };
            let Some(operand) = delete.children().last().map(unparen) else { continue };
            if scopes.decl_of(operand) != Some(tested)
                || inner.text().contains(&b'/') && cx.text_of(inner).contains("//")
            {
                continue;
            }
            let range = statement.text_range();
            let replacement = cx.text_of(inner).to_owned();
            cx.report(*condition, "`delete` accepts a null pointer, so this test is not needed")
                .fix(
                    Applicability::Safe,
                    "delete without the test",
                    vec![Edit { span: Span::new(range.start, range.end), replacement }],
                )
                .emit();
        }
    }
}
