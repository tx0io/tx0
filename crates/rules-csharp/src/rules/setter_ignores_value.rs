use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ACCESSOR, BLOCK, EXPLICIT_INTERFACE, INDEXER_DECL, NAME_REF, PROPERTY_DECL, THROW_EXPR, THROW_STMT,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::TriviaClass;

use super::info;
use crate::syntax::{body, name_text};

/// A `set` accessor that does not read `value` drops what the caller assigns; usually the
/// assignment to the backing field reads another variable by mistake. Setters that throw,
/// that are empty on purpose with a comment, or that belong to an explicit interface
/// implementation are left alone.
pub(crate) struct SetterIgnoresValue(RuleInfo);

impl SetterIgnoresValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "setter-ignores-value",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a property's setter never uses `value`, so the assigned value is lost",
        ))
    }
}

impl Default for SetterIgnoresValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SetterIgnoresValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for accessor in cx.nodes_of(ACCESSOR) {
            if !accessor.child_tokens().any(|t| t.text() == b"set" || t.text() == b"init") {
                continue;
            }
            let Some(body) = body(accessor) else { continue };
            let reads = body.descendants().any(|n| n.kind() == NAME_REF && n.text() == b"value");
            let throws = body.descendants().any(|n| n.kind() == THROW_STMT || n.kind() == THROW_EXPR);
            let empty = body.kind() == BLOCK && body.children().next().is_none();
            let commented =
                body.tokens().any(|t| t.leading_trivia().any(|p| p.class() == TriviaClass::Comment));
            let property =
                accessor.ancestors().find(|a| a.kind() == PROPERTY_DECL || a.kind() == INDEXER_DECL);
            let explicit = property.is_some_and(|p| p.child(EXPLICIT_INTERFACE).is_some());
            if reads || throws || empty || commented || explicit {
                continue;
            }
            let name = property.map(name_text).filter(|n| !n.is_empty()).unwrap_or_else(|| "this".to_owned());
            cx.report(accessor, format!("the setter of `{name}` never uses `value`")).emit();
        }
    }
}
