use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{BREAK_STMT, CASE_CLAUSE, COLON, COMM_CLAUSE, IDENT};
use tx0_rule::{Context, Rule, remove_statement};
use tx0_syntax::SyntaxNode;

use super::info;

/// `case x: f(); break`: a case of a `switch` or `select` ends by itself, so a `break`
/// without a label as its last statement does nothing. A case whose only statement is
/// `break` is left alone, since that is a common way to say that it does nothing on purpose.
///
/// The fix removes the statement, with its line when nothing else is on it.
pub(crate) struct RedundantBreak(RuleInfo);

impl RedundantBreak {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-break",
            Tier::All,
            Level::Warning,
            &["style"],
            "a `break` ends a case that would end anyway",
        ))
    }
}

impl Default for RedundantBreak {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantBreak {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        for clause in tree.root().descendants().filter(|n| n.kind() == CASE_CLAUSE || n.kind() == COMM_CLAUSE)
        {
            let Some(colon) = clause.child_token(COLON) else { continue };
            let body: Vec<SyntaxNode<'_>> =
                clause.children().filter(|n| n.text_range().start >= colon.text_range().end).collect();
            let [.., _, last] = body.as_slice() else { continue };
            if last.kind() != BREAK_STMT || last.child_token(IDENT).is_some() {
                continue;
            }
            let edit = remove_statement(cx.text(), *last);
            let mut report = cx.report(*last, "this `break` is redundant: a case ends by itself");
            if let Some(edit) = edit {
                report = report.fix(Applicability::Safe, "remove the `break`", vec![edit]);
            }
            report.emit();
        }
    }
}
