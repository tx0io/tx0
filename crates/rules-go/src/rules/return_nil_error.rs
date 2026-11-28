use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BINARY_EXPR, EQ_EQ, EXPR_LIST, IF_STMT, NAME, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::{Scopes, Target};
use crate::syntax::{If, error_like, is_nil, may_change, operator, statements, unparen};

/// `if err == nil { return nil, err }`: the branch runs only when `err` is nil, so it
/// returns no error, and here no value either. The condition was almost always meant to
/// be `err != nil`.
///
/// The condition must be `err == nil` or `nil == err` for a variable whose name marks it as
/// an error (`err`, or ending in `err` or `Err`), and a `return` among the statements of
/// the branch itself must give that variable as its last result and `nil` for every other
/// result, with no statement of the branch assigning the variable before. A `return err`
/// alone is a roundabout `return nil` that could be deliberate and is not reported.
pub(crate) struct ReturnNilError(RuleInfo);

impl ReturnNilError {
    pub(crate) fn new() -> Self {
        Self(info(
            "return-nil-error",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an error variable is returned in the branch where it was just found to be nil",
        ))
    }
}

impl Default for ReturnNilError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReturnNilError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(parts) = If::of(stmt) else { continue };
            let condition = unparen(parts.condition);
            if condition.kind() != BINARY_EXPR || operator(condition) != Some(EQ_EQ) {
                continue;
            }
            let mut operands = condition.children().map(unparen);
            let (Some(left), Some(right)) = (operands.next(), operands.next()) else { continue };
            let variable = if is_nil(&scopes, right) {
                left
            } else if is_nil(&scopes, left) {
                right
            } else {
                continue;
            };
            if variable.kind() != NAME || !error_like(variable.text()) {
                continue;
            }
            let target = scopes.resolve(variable);
            if !matches!(target, Target::Decl(_)) {
                continue;
            }
            for ret in statements(parts.then) {
                if ret.kind() != RETURN_STMT {
                    if may_change(ret, variable.text()) {
                        break;
                    }
                    continue;
                }
                let results: Vec<_> =
                    ret.child(EXPR_LIST).map(|l| l.children().map(unparen).collect()).unwrap_or_default();
                let Some((last, others)) = results.split_last() else { break };
                let same = last.kind() == NAME && scopes.resolve(*last) == target;
                if same && !others.is_empty() && others.iter().all(|o| is_nil(&scopes, *o)) {
                    let name = String::from_utf8_lossy(variable.text()).into_owned();
                    cx.report(
                        *last,
                        format!("`{name}` is nil in this branch, so nothing and no error are returned"),
                    )
                    .label(condition, "the branch runs only when this holds")
                    .note(format!("`{name} != nil` may have been meant"))
                    .emit();
                }
                break;
            }
        }
    }
}
