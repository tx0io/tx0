use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BLOCK, EXCEPT_CLAUSE, STAR, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::unparen;

/// `except* ExceptionGroup:`: an `except*` clause matches the exceptions inside a group
/// and hands them over as a new group, so naming a group type there makes no sense, and
/// Python raises `TypeError` when such a clause is reached. A plain `except
/// ExceptionGroup:` catches the group as a whole.
pub(crate) struct StarHandlerGroupType(RuleInfo);

impl StarHandlerGroupType {
    pub(crate) fn new() -> Self {
        Self(info(
            "star-handler-group-type",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a star handler is written for a whole exception group type",
        ))
    }
}

impl Default for StarHandlerGroupType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StarHandlerGroupType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXCEPT_CLAUSE])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for clause in cx.nodes_of(EXCEPT_CLAUSE) {
            if clause.child_token(STAR).is_none() {
                continue;
            }
            let Some(types) = clause.first_child().filter(|t| t.kind() != BLOCK).map(unparen) else {
                continue;
            };
            let items: Vec<SyntaxNode<'_>> =
                if types.kind() == TUPLE_EXPR { types.children().collect() } else { vec![types] };
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            for item in items {
                if let Some(name @ ("ExceptionGroup" | "BaseExceptionGroup")) = scopes.builtin(unparen(item))
                {
                    cx.report(
                        item,
                        format!("`except*` cannot match `{name}`, so this clause raises `TypeError`"),
                    )
                    .note("catch the whole group with a plain `except`")
                    .emit();
                }
            }
        }
    }
}
