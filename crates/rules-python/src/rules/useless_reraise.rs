use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BLOCK, ELSE_CLAUSE, EXCEPT_CLAUSE, FINALLY_CLAUSE, IDENT, NAME, RAISE_STMT, TRY_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;

/// `try: ... except ValueError: raise` with nothing else: catching an exception only to
/// raise it again as it was does the same as not catching it, and makes readers look for
/// a reason that is not there.
///
/// Reported is a `try` statement whose every handler only re-raises, with a bare `raise`
/// or `raise e` of its own name, and that has no `else` or `finally`. When another handler
/// does something, a re-raising handler before it keeps those exceptions from reaching
/// it, which is a reason to have it.
pub(crate) struct UselessReraise(RuleInfo);

impl UselessReraise {
    pub(crate) fn new() -> Self {
        Self(info(
            "useless-reraise",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "every `except` clause of a `try` raises the caught exception again unchanged",
        ))
    }
}

impl Default for UselessReraise {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether a handler only raises what it caught.
fn only_reraises(clause: SyntaxNode<'_>) -> bool {
    let Some(block) = clause.child(BLOCK) else { return false };
    let statements: Vec<_> = block.children().collect();
    let [stmt] = statements.as_slice() else { return false };
    if stmt.kind() != RAISE_STMT {
        return false;
    }
    match stmt.first_child() {
        None => true,
        Some(raised) => {
            let bound = clause.child_token(IDENT).map(tx0_syntax::SyntaxToken::text);
            raised.kind() == NAME && stmt.children().count() == 1 && bound == Some(raised.text())
        }
    }
}

impl Rule for UselessReraise {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[TRY_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(TRY_STMT) {
            if stmt.child(FINALLY_CLAUSE).is_some() || stmt.child(ELSE_CLAUSE).is_some() {
                continue;
            }
            let clauses: Vec<_> = stmt.children().filter(|c| c.kind() == EXCEPT_CLAUSE).collect();
            if clauses.is_empty() || !clauses.iter().all(|c| only_reraises(*c)) {
                continue;
            }
            let Some(keyword) = clauses[0].first_token() else { continue };
            let range = keyword.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(stmt),
                "this handler raises what it caught unchanged, which is the same as not catching it",
            )
            .emit();
        }
    }
}
