use tx0_c::kind::{COMPOUND_STMT, ELSE_KW, EXPR_STMT, IF_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function, null_tested};
use crate::scope::Scopes;
use crate::syntax::Call;

/// `if (p) free(p);` or `if (p != NULL) { free(p); }`: `free` does nothing when given
/// NULL, so the test adds a branch and says nothing. The fix keeps only the call.
pub(crate) struct NullCheckBeforeFree(RuleInfo);

impl NullCheckBeforeFree {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-check-before-free",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a pointer is tested for NULL before `free`, which accepts NULL anyway",
        ))
    }
}

impl Default for NullCheckBeforeFree {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullCheckBeforeFree {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"free") {
            return;
        }
        for stmt in cx.nodes_of(IF_STMT) {
            if stmt.child_token(ELSE_KW).is_some() {
                continue;
            }
            let mut parts = stmt.children();
            let (Some(condition), Some(body), None) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            let Some(decl) = null_tested(&scopes, condition, false) else { continue };
            let Some(call_stmt) = only_statement(body) else { continue };
            let Some(call) = call_stmt.first_child().and_then(Call::of) else { continue };
            if call.name() != b"free"
                || call.arguments().is_none_or(|a| a.len() != 1 || scopes.decl_of(a[0]) != Some(decl))
            {
                continue;
            }
            if !as_written(&scopes, stmt) || crate::syntax::has_directive(stmt) {
                continue;
            }
            let replacement = cx.text_of(call_stmt).to_owned();
            cx.report(condition, "`free` accepts NULL, so this test is not needed")
                .fix(Applicability::Safe, "call `free` without the test", vec![replace(stmt, replacement)])
                .emit();
        }
    }
}

/// The one expression statement of a body, braced or not.
fn only_statement(body: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let stmt = if body.kind() == COMPOUND_STMT {
        let mut children = body.children();
        let (Some(only), None) = (children.next(), children.next()) else { return None };
        only
    } else {
        body
    };
    (stmt.kind() == EXPR_STMT).then_some(stmt)
}
