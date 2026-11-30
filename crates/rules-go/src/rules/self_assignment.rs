use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{ASSIGN_STMT, BLOCK, CASE_CLAUSE, COMM_CLAUSE, EQ, EXPR_LIST, FUNC_DECL, IDENT, NAME};
use tx0_rule::{Context, Rule, Triggers, remove_statement};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{may_vary, same_tokens, statements};

/// `x = x`: an assignment of a variable to itself does nothing, and usually stands for an
/// assignment to something else, such as a field of the same name.
///
/// Where every target of the statement is a variable assigned to itself, the fix removes
/// the statement. It is safe when the variable is named elsewhere in the function at least
/// twice, so that it stays used. Otherwise it is offered as unsafe, since the compiler
/// rejects a local variable that is declared and never used. A field or element assigned to
/// itself gets no fix: reading it can panic, on a nil pointer or an index out of range.
pub(crate) struct SelfAssignment(RuleInfo);

impl SelfAssignment {
    pub(crate) fn new() -> Self {
        Self(info(
            "self-assignment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is assigned to itself",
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
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            if stmt.child_token(EQ).is_none() {
                continue;
            }
            let lists: Vec<SyntaxNode<'_>> = stmt.children().filter(|n| n.kind() == EXPR_LIST).collect();
            let [left, right] = lists.as_slice() else { continue };
            let (left, right): (Vec<_>, Vec<_>) = (left.children().collect(), right.children().collect());
            if left.len() != right.len() {
                continue;
            }
            let selves: Vec<SyntaxNode<'_>> = left
                .iter()
                .zip(&right)
                .filter(|(l, r)| {
                    let blank = l.kind() == NAME && l.text() == b"_";
                    !blank && same_tokens(**l, **r) && !may_vary(**l)
                })
                .map(|(l, _)| *l)
                .collect();
            let mut fix = removal(cx, stmt, &selves, left.len());
            for target in selves {
                let text = cx.text_of(target).to_owned();
                let mut report = cx
                    .report(target, format!("`{text}` is assigned to itself"))
                    .note("an assignment of a value to itself has no effect");
                if let Some((applicability, edit)) = fix.take() {
                    report = report.fix(applicability, "remove the assignment", vec![edit]);
                }
                report.emit();
            }
        }
    }
}

/// The fix that removes a statement whose every target, `count` in all, is a variable in
/// `selves`, if it stands in a list of statements alone on its line or before a comment.
fn removal(
    cx: &Context<'_>,
    stmt: SyntaxNode<'_>,
    selves: &[SyntaxNode<'_>],
    count: usize,
) -> Option<(Applicability, tx0_diagnostics::Edit)> {
    if selves.len() != count || selves.iter().any(|t| t.kind() != NAME) {
        return None;
    }
    let list = stmt.parent()?;
    if ![BLOCK, CASE_CLAUSE, COMM_CLAUSE].contains(&list.kind()) || !statements(list).contains(&stmt) {
        return None;
    }
    let edit = remove_statement(cx.text(), stmt)?;
    let function = stmt.ancestors().find(|a| a.kind() == FUNC_DECL);
    let used = selves.iter().all(|target| {
        let inside = |t: &tx0_syntax::SyntaxToken<'_>| {
            let at = t.text_range().start;
            stmt.text_range().start <= at && at < stmt.text_range().end
        };
        let others = function.map_or(0, |f| {
            f.tokens().filter(|t| t.kind() == IDENT && t.text() == target.text() && !inside(t)).count()
        });
        others >= 2
    });
    let applicability = if used { Applicability::Safe } else { Applicability::Unsafe };
    Some((applicability, edit))
}
