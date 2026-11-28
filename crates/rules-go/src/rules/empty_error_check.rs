use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, IF_STMT, NAME};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{If, operator, unparen};

/// `if err != nil {}`: an error that is checked and then not handled is lost without a
/// trace. Usually the handling was meant to be written later.
///
/// The variable must be named `err` or end in `Err`, the block must have no statements and
/// there must be no `else`, since `if err != nil {} else { ... }` is a way, if an odd one,
/// of handling the error. An error that is dropped on purpose reads better as `_ = err`
/// with a comment that says why.
pub(crate) struct EmptyErrorCheck(RuleInfo);

impl EmptyErrorCheck {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-error-check",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an error is checked but not handled",
        ))
    }
}

impl Default for EmptyErrorCheck {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyErrorCheck {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT).filter_map(If::of) {
            if stmt.otherwise.is_some() || stmt.then.first_child().is_some() {
                continue;
            }
            let Some(error) = checked_error(unparen(stmt.condition)) else { continue };
            let name = cx.text_of(error).to_owned();
            cx.report(stmt.condition, format!("`{name}` is checked, but nothing handles it"))
                .note("handle the error, or drop it with `_ =` and a comment that says why")
                .emit();
        }
    }
}

/// The variable in a condition such as `err != nil` or `nil != closeErr`.
fn checked_error(condition: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if condition.kind() != BINARY_EXPR || operator(condition)? != BANG_EQ {
        return None;
    }
    let operands: Vec<SyntaxNode<'_>> = condition.children().map(unparen).collect();
    let [left, right] = operands.as_slice() else { return None };
    let is_nil = |n: SyntaxNode<'_>| n.kind() == NAME && n.text() == b"nil";
    let is_error = |n: SyntaxNode<'_>| n.kind() == NAME && (n.text() == b"err" || n.text().ends_with(b"Err"));
    if is_nil(*right) && is_error(*left) {
        Some(*left)
    } else if is_nil(*left) && is_error(*right) {
        Some(*right)
    } else {
        None
    }
}
