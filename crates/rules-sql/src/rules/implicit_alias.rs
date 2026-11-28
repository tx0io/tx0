use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ALIAS, AS_KW, SELECT_ITEM};

use super::info;

/// `SELECT price total` names a column without `AS`, which reads like a missing comma
/// between two columns, and indeed a missing comma produces exactly this.
pub(crate) struct ImplicitAlias(RuleInfo);

impl ImplicitAlias {
    pub(crate) fn new() -> Self {
        Self(info(
            "implicit-alias",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a column alias is written without `AS`",
        ))
    }
}

impl Default for ImplicitAlias {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ImplicitAlias {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for alias in cx.nodes_of(ALIAS) {
            if alias.parent().is_some_and(|p| p.kind() == SELECT_ITEM)
                && alias.child_token(AS_KW).is_none()
                && alias.next_sibling().is_none()
                && alias.parent().and_then(tx0_syntax::SyntaxNode::first_child) != Some(alias)
            {
                super::report(cx, alias, "an alias without `AS` reads like a missing comma").emit();
            }
        }
    }
}
