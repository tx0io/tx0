use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit};
use tx0_rule::{Context, Rule, Triggers, remove_statement};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    ARRAY_EXPR, ASSIGN_EXPR, BLOCK, CASE_CLAUSE, DEFAULT_CLAUSE, EXPR_STMT, IDENT, IF_STMT, MODULE_BLOCK,
    NAME_REF, SOURCE_FILE, SPREAD_ELEMENT, WITH_STMT,
};

use super::info;
use crate::syntax::{holes, operation, recovered, same_tokens, statements, unparen};

/// `x = x`, and `[a, b] = [a, b]`: assigning a variable to itself does nothing, and usually
/// stands for an assignment to something else, such as a property of the same name.
///
/// Only variables are checked. `el.textContent = el.textContent` can run a setter, which is
/// sometimes the point, as in `location.href = location.href`. The logical assignments
/// `x ||= x`, `x &&= x` and `x ??= x` are reported too, since they assign nothing new
/// either. Names inside a `with` statement may be properties, and are left alone. An
/// assignment that makes up a whole branch of an `if` statement, as in
/// `else x = x`, says on purpose that the value stays.
///
/// Where every target of the statement is assigned to itself, the fix removes the
/// statement. It is safe when each variable is named at least twice elsewhere in the file,
/// so that it stays used; otherwise it is offered as unsafe, since a compiler set to reject
/// unused variables may then reject it. No fix is offered where removing the statement
/// could join the lines around it into one expression, as when the next line starts with
/// `(` and the line before has no semicolon.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable is assigned to itself",
        ))
    }
}

impl Default for SelfAssignment {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelfAssignment {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !["=", "||=", "&&=", "??="].contains(&op.operator) {
                continue;
            }
            let (target, value) = (unparen(op.left), unparen(op.right));
            let pairs: Vec<(SyntaxNode<'_>, SyntaxNode<'_>)> =
                if target.kind() == ARRAY_EXPR && op.operator == "=" {
                    let (left, right): (Vec<_>, Vec<_>) =
                        (target.children().collect(), value.children().collect());
                    let spread = left.iter().chain(&right).any(|n| n.kind() == SPREAD_ELEMENT);
                    if value.kind() != ARRAY_EXPR
                        || left.len() != right.len()
                        || spread
                        || holes(target) != holes(value)
                    {
                        continue;
                    }
                    left.into_iter().zip(right).collect()
                } else {
                    vec![(target, value)]
                };
            let count = pairs.len();
            let mut selves = Vec::new();
            for (left, right) in pairs {
                let (left, right) = (unparen(left), unparen(right));
                if left.kind() != NAME_REF || !same_tokens(left, right) {
                    continue;
                }
                if left.ancestors().any(|a| a.kind() == WITH_STMT) || recovered(left) || whole_branch(expr) {
                    continue;
                }
                selves.push(left);
            }
            let mut fix = if selves.len() == count { removal(cx, expr, &selves) } else { None };
            for left in selves {
                let text = cx.text_of(left).to_owned();
                let mut report = cx
                    .report(left, format!("`{text}` is assigned to itself"))
                    .note("an assignment of a variable to itself has no effect");
                if let Some((applicability, edit)) = fix.take() {
                    report = report.fix(applicability, "remove the assignment", vec![edit]);
                }
                report.emit();
            }
        }
    }
}

/// The fix that removes the statement of an assignment whose every target, `selves`, is
/// assigned to itself, if the statement stands in a list of statements.
fn removal(
    cx: &Context<'_>,
    expr: SyntaxNode<'_>,
    selves: &[SyntaxNode<'_>],
) -> Option<(Applicability, Edit)> {
    let stmt = expr.parent().filter(|s| s.kind() == EXPR_STMT)?;
    let list = stmt.parent()?;
    if ![BLOCK, SOURCE_FILE, MODULE_BLOCK, CASE_CLAUSE, DEFAULT_CLAUSE].contains(&list.kind()) {
        return None;
    }
    let before = stmt.first_token()?.prev_token();
    let after = stmt.last_token()?.next_token();
    let ended = before.is_none_or(|t| matches!(t.text(), b";" | b"{"));
    let continues = after.is_some_and(|t| t.text().first().is_some_and(|c| b"([`+-/<".contains(c)));
    if !ended && continues {
        return None;
    }
    let edit = remove_statement(cx.text(), stmt)?;
    let range = stmt.text_range();
    let used = selves.iter().all(|name| {
        let others = cx
            .tree()
            .root()
            .tokens()
            .filter(|t| {
                let at = t.text_range().start;
                t.kind() == IDENT && t.text() == name.text() && !(range.start <= at && at < range.end)
            })
            .count();
        others >= 2
    });
    Some((if used { Applicability::Safe } else { Applicability::Unsafe }, edit))
}

/// Whether an assignment is the only statement of a branch of an `if` statement.
fn whole_branch(expr: SyntaxNode<'_>) -> bool {
    let Some(stmt) = expr.parent().filter(|s| s.kind() == EXPR_STMT) else { return false };
    let Some(parent) = stmt.parent() else { return false };
    let branch = if parent.kind() == BLOCK && statements(parent).count() == 1 { parent } else { stmt };
    branch.parent().is_some_and(|p| p.kind() == IF_STMT && p.first_child() != Some(branch))
}
