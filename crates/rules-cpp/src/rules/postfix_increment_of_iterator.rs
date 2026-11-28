use tx0_cpp::kind::{FOR_STMT, MINUS2, PLUS2, POSTFIX_EXPR};
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::MemberCall;
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Postfix `++` on a class type returns the old value, so it copies the iterator; in the step
/// of a loop the copy is thrown away. Prefix `++it` does the same without the copy. The fix
/// rewrites the step. Iterators are recognised by a declaration that names an iterator type or
/// starts from `begin()`.
pub(crate) struct PostfixIncrementOfIterator(RuleInfo);

impl PostfixIncrementOfIterator {
    pub(crate) fn new() -> Self {
        Self(info(
            "postfix-increment-of-iterator",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "the step of a `for` loop increments an iterator with `it++`, which copies the iterator for a value nobody uses",
        ))
    }
}

impl Default for PostfixIncrementOfIterator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PostfixIncrementOfIterator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("++") && !cx.text().contains("--") {
            return;
        }
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(FOR_STMT) {
            let children: Vec<_> = statement.children().collect();
            let [.., step, _body] = children.as_slice() else { continue };
            let step = unparen(*step);
            if step.kind() != POSTFIX_EXPR {
                continue;
            }
            let Some(op) = step.child_tokens().find(|t| t.kind() == PLUS2 || t.kind() == MINUS2) else {
                continue;
            };
            let Some(operand) = step.first_child() else { continue };
            let Some(decl) = scopes.decl_of(operand) else { continue };
            let declared_iterator =
                decl.specifiers.is_some_and(|s| s.text().windows(8).any(|w| w == b"iterator"));
            let from_begin = decl
                .node
                .children()
                .last()
                .and_then(|v| MemberCall::of(unparen(v)))
                .is_some_and(|c| matches!(c.name, b"begin" | b"cbegin" | b"rbegin" | b"end" | b"find"));
            if !declared_iterator && !from_begin {
                continue;
            }
            let written = String::from_utf8_lossy(op.text()).into_owned();
            let range = step.text_range();
            let replacement = format!("{written}{}", cx.text_of(operand));
            cx.report(step, format!("the iterator is copied by postfix `{written}`"))
                .fix(
                    Applicability::Safe,
                    format!("write `{replacement}`"),
                    vec![Edit { span: Span::new(range.start, range.end), replacement: replacement.clone() }],
                )
                .emit();
        }
    }
}
