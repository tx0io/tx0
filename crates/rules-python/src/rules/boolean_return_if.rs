use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Span;
use tx0_python::kind::{FALSE_KW, IF_KW, IF_STMT, LITERAL, RETURN_STMT, TRUE_KW};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::syntax::If;

use super::info;

/// `if x > 0: return True else: return False` spells out what `return x > 0` says. When the
/// condition is not already a `bool`, `return bool(...)` keeps the result the same. Reported
/// are `if` statements without `elif` whose `if` and `else` blocks each consist of one
/// `return` of opposite boolean literals.
pub(crate) struct BooleanReturnIf(RuleInfo);

impl BooleanReturnIf {
    pub(crate) fn new() -> Self {
        Self(info(
            "boolean-return-if",
            Tier::All,
            Level::Note,
            &["style"],
            "an `if` returns `True` in one branch and `False` in the other, instead of returning the condition",
        ))
    }
}

impl Default for BooleanReturnIf {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanReturnIf {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(branches) = If::of(stmt) else { continue };
            let ([(_, then)], Some(otherwise)) = (branches.branches.as_slice(), branches.otherwise) else {
                continue;
            };
            let (Some(a), Some(b)) = (returned_bool(*then), returned_bool(otherwise)) else { continue };
            if a != b {
                let Some(keyword) = stmt.child_token(IF_KW) else { continue };
                let range = keyword.text_range();
                cx.report_span(
                    Span::new(range.start, range.end),
                    crate::symbol(stmt),
                    "this `if` returns `True` or `False`; returning the condition says the same",
                )
                .emit();
            }
        }
    }
}

/// Whether a block is a single `return True` (`Some(true)`) or `return False`.
fn returned_bool(block: SyntaxNode<'_>) -> Option<bool> {
    let stmts: Vec<_> = block.children().collect();
    let [only] = stmts.as_slice() else { return None };
    let value = only.first_child().filter(|_| only.kind() == RETURN_STMT)?;
    let token = value.first_token().filter(|_| value.kind() == LITERAL)?;
    match token.kind() {
        k if k == TRUE_KW => Some(true),
        k if k == FALSE_KW => Some(false),
        _ => None,
    }
}
