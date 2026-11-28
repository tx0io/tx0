use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{imports_from, is_true, keyword};

use super::info;

/// `graphiql=True` in Graphene's and Strawberry's views serves an explorer that lists every type,
/// field and argument of the API to anyone who opens it, which helps attackers map it. It is
/// meant for development.
pub(crate) struct GraphiqlExplorerOn(RuleInfo);

impl GraphiqlExplorerOn {
    pub(crate) fn new() -> Self {
        Self(info(
            "graphiql-explorer-on",
            Tier::Strict,
            Level::Note,
            &["security"],
            "a GraphQL view is served with its interactive explorer turned on, which publishes the whole schema",
        ))
    }
}

impl Default for GraphiqlExplorerOn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GraphiqlExplorerOn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("graphiql")
            || !(imports_from(cx, "graphene_django")
                || imports_from(cx, "strawberry")
                || imports_from(cx, "graphene"))
        {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if let Some(value) = keyword(call, b"graphiql").filter(|v| is_true(*v)) {
                cx.report(value, "the GraphQL explorer publishes the schema to every visitor").emit();
            }
        }
    }
}
