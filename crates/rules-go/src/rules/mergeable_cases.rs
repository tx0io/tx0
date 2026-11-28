use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{CASE_CLAUSE, COLON, EXPR_LIST, FALLTHROUGH_STMT, SWITCH_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{after_comment, same_tokens};

/// `case a: f()` followed by `case b: f()`: adjacent cases with the same body can be one
/// case, `case a, b: f()`, which says that they are handled alike and keeps them alike.
///
/// Merging keeps the order in which the expressions are tested, so it changes nothing.
/// Left out are `default`, bodies that end in `fallthrough`, which would then run once
/// instead of twice, and type switches, where the bound variable has a different type in
/// each case.
///
/// This rule is in the strict tier: listing cases one by one is often deliberate, with a
/// comment for each, and common in generated code. The fix is offered when it removes no
/// comments.
pub(crate) struct MergeableCases(RuleInfo);

impl MergeableCases {
    pub(crate) fn new() -> Self {
        Self(info(
            "mergeable-cases",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "adjacent cases of a switch have the same body",
        ))
    }
}

impl Default for MergeableCases {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MergeableCases {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SWITCH_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for switch in cx.nodes_of(SWITCH_STMT) {
            let clauses: Vec<SyntaxNode<'_>> =
                switch.children().filter(|n| n.kind() == CASE_CLAUSE).collect();
            for pair in clauses.windows(2) {
                let (Some(first), Some(second)) = (Case::of(pair[0]), Case::of(pair[1])) else { continue };
                let Some(last) = first.body.last() else { continue };
                if last.kind() == FALLTHROUGH_STMT
                    || first.body.len() != second.body.len()
                    || !first.body.iter().zip(&second.body).all(|(a, b)| same_tokens(*a, *b))
                {
                    continue;
                }
                let mut report = cx
                    .report(second.list, "this case has the same body as the one before it")
                    .label(first.list, "same body as this case");
                // `case a:` body `case b:` becomes `case a, b:`.
                let (start, end) = (first.list.text_range().end, second.list.text_range().start);
                let mut removed = std::iter::successors(first.list.last_token(), |t| t.next_token())
                    .skip(1)
                    .take_while(|t| t.text_range().start <= end);
                if !removed.any(after_comment) {
                    let edit = Edit { span: Span::new(start, end), replacement: ", ".to_owned() };
                    report = report.fix(Applicability::Safe, "merge the two cases", vec![edit]);
                }
                report.emit();
            }
        }
    }
}

/// An expression case and the statements of its body.
struct Case<'a> {
    list: SyntaxNode<'a>,
    body: Vec<SyntaxNode<'a>>,
}

impl<'a> Case<'a> {
    fn of(clause: SyntaxNode<'a>) -> Option<Self> {
        let list = clause.child(EXPR_LIST)?;
        let colon = clause.child_token(COLON)?.text_range().end;
        let body = clause.children().filter(|n| n.text_range().start >= colon).collect();
        Some(Self { list, body })
    }
}
