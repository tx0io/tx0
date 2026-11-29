use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{CALL_EXPR, INDEX_EXPR, MEMBER_EXPR, NON_NULL_EXPR, QUESTION_DOT};

use super::info;
use crate::syntax::recovered;

/// `const name = user?.name!`, `config?.get("a")!`: `?.` says that the value before it may be
/// missing, and `!` right after says that the result is certainly there. Both cannot be
/// true. If the `?.` stops early, the result is `undefined`, and what follows the `!` throws
/// or works with `undefined` while the type says it cannot.
///
/// Reported are non-null assertions that end an optional chain. Inside a chain, as in
/// `user?.profile!.name`, TypeScript applies the `!` only when the chain goes on, which is
/// a sound claim, and that form is left alone. Some code writes `x?.flags! & mask` on
/// purpose, relying on `undefined & mask` being `0`, which is why the rule is recommended
/// rather than on by default.
pub(crate) struct BangAfterOptionalChain(RuleInfo);

impl BangAfterOptionalChain {
    pub(crate) fn new() -> Self {
        Self(info(
            "bang-after-optional-chain",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`!` claims that an optional chain, which may give `undefined`, is set",
        ))
    }
}

impl Default for BangAfterOptionalChain {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BangAfterOptionalChain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[NON_NULL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assertion in cx.nodes_of(NON_NULL_EXPR) {
            let Some(operand) = assertion.first_child() else { continue };
            let continues = assertion.parent().is_some_and(|p| {
                [MEMBER_EXPR, INDEX_EXPR, CALL_EXPR].contains(&p.kind()) && p.first_child() == Some(assertion)
            });
            if continues || !optional_chain(operand) || recovered(assertion) {
                continue;
            }
            cx.report(assertion, "this `!` contradicts the `?.` before it, which may give `undefined`")
                .emit();
        }
    }
}

/// Whether an expression is a chain of member accesses, element accesses and calls with a
/// `?.` in it, outside parentheses.
fn optional_chain(expr: SyntaxNode<'_>) -> bool {
    let mut node = Some(expr);
    while let Some(current) =
        node.filter(|n| [MEMBER_EXPR, INDEX_EXPR, CALL_EXPR, NON_NULL_EXPR].contains(&n.kind()))
    {
        if current.child_token(QUESTION_DOT).is_some() {
            return true;
        }
        node = current.first_child();
    }
    false
}
