use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, EXPR_LIST, FOR_CLAUSE, NAME, SHORT_VAR_DECL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{for_clause, may_change, may_vary_besides_len, one_line, same_tokens, step};

/// `for j := 0; j < n; i++`: a loop that declares and tests one variable but steps another
/// never changes the one it tests. This is the typical slip in nested loops, where the step
/// of the outer loop was copied.
///
/// The init statement must declare exactly the variable that the condition tests, the
/// condition must not mention the stepped variable, as in `for lo := 0; lo < hi; hi--`,
/// nor call anything but `len` and `cap`, as iterators do in
/// `for it := m.Iter(); it.Next(); n++`, and the body must not change the declared
/// variable.
pub(crate) struct WrongLoopVariable(RuleInfo);

impl WrongLoopVariable {
    pub(crate) fn new() -> Self {
        Self(info(
            "wrong-loop-variable",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a loop tests one variable and steps another",
        ))
    }
}

impl Default for WrongLoopVariable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WrongLoopVariable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(FOR_CLAUSE) {
            let [Some(init), Some(condition), Some(post)] = for_clause(clause) else { continue };
            let Some(declared) = declared(init) else { continue };
            let Some((stepped, _)) = step(post) else { continue };
            let mentions = |name: SyntaxNode<'_>| {
                condition.descendants().any(|n| n.kind() == NAME && same_tokens(n, name))
            };
            let body = clause.next_sibling().filter(|n| n.kind() == BLOCK);
            if same_tokens(declared, stepped)
                || may_vary_besides_len(condition)
                || !mentions(declared)
                || mentions(stepped)
                || body.is_none_or(|b| may_change(b, declared.text()))
            {
                continue;
            }
            let (tested, post_text) = (one_line(cx, declared), one_line(cx, post));
            cx.report(post, format!("the loop tests `{tested}`, but `{post_text}` steps another variable"))
                .label(condition, "the loop condition")
                .emit();
        }
    }
}

/// The one variable that a short variable declaration declares.
fn declared(init: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    if init.kind() != SHORT_VAR_DECL {
        return None;
    }
    let mut names = init.child(EXPR_LIST)?.children();
    let name = names.next().filter(|n| n.kind() == NAME)?;
    names.next().is_none().then_some(name)
}
