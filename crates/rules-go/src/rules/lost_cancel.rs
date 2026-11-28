use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, CALL_EXPR, EXPR_LIST, IDENT, NAME, SHORT_VAR_DECL, VAR_SPEC};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use super::info;
use crate::scope::{self, Scopes};

/// `ctx, _ := context.WithTimeout(parent, d)`: the cancel function is thrown away, so the
/// new context, and its timer, stay alive until the parent is canceled or the deadline
/// passes, however early the work is done.
///
/// `context` is resolved through the import of the file. Only the blank identifier is
/// recognized as discarding the function; a cancel function that is kept but never
/// called needs data flow and is not reported.
pub(crate) struct LostCancel(RuleInfo);

impl LostCancel {
    pub(crate) fn new() -> Self {
        Self(info(
            "lost-cancel",
            Tier::Default,
            Level::Warning,
            &["bug", "resources"],
            "the cancel function of a derived context is discarded",
        ))
    }
}

impl Default for LostCancel {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions of `context` that return a context and its cancel function.
const WITH_CANCEL: [&str; 6] =
    ["WithCancel", "WithCancelCause", "WithDeadline", "WithDeadlineCause", "WithTimeout", "WithTimeoutCause"];

impl Rule for LostCancel {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.imports(&["context"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        if !scope::imports(tree, b"context") {
            return;
        }
        let scopes = Scopes::of(cx);
        let assignments = [SHORT_VAR_DECL, ASSIGN_STMT, VAR_SPEC];
        for assignment in tree.root().descendants().filter(|n| assignments.contains(&n.kind())) {
            if !discards_second(assignment) {
                continue;
            }
            let Some(call) = single_value(assignment).filter(|v| v.kind() == CALL_EXPR) else { continue };
            let Some((b"context", function)) = call.first_child().and_then(|c| scopes.imported(c)) else {
                continue;
            };
            let function = String::from_utf8_lossy(function);
            if WITH_CANCEL.contains(&&*function) {
                let package =
                    call.first_child().and_then(SyntaxNode::first_child).map_or("", |p| cx.text_of(p));
                cx.report(call, format!("the cancel function of `{package}.{function}` is discarded"))
                    .note("call it when the work is done, usually with `defer`, to release the context")
                    .emit();
            }
        }
    }
}

/// Whether the assignment has two targets and the second is `_`.
fn discards_second(assignment: SyntaxNode<'_>) -> bool {
    if assignment.kind() == VAR_SPEC {
        let names: Vec<&[u8]> =
            assignment.child_tokens().filter(|t| t.kind() == IDENT).map(SyntaxToken::text).collect();
        return matches!(names.as_slice(), [_, b"_"]);
    }
    let Some(targets) = assignment.child(EXPR_LIST) else { return false };
    let targets: Vec<SyntaxNode<'_>> = targets.children().collect();
    matches!(targets.as_slice(), [_, blank] if blank.kind() == NAME && blank.text() == b"_")
}

/// The value of an assignment that has exactly one.
fn single_value(assignment: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let values = assignment.children().filter(|n| n.kind() == EXPR_LIST).last()?;
    let mut values = values.children();
    let value = values.next()?;
    values.next().is_none().then_some(value)
}
