use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{CLASS_BODY, FUNCTION_DECL, METHOD, NAME, OBJECT_EXPR, PROPERTY};

use super::info;

/// Anything with a `then` method is taken for a promise: `await obj` calls `obj.then` and
/// waits for it to call back, and resolving a promise with such an object adopts its
/// `then`. An object that only happens to have a method named `then` hangs or misbehaves.
///
/// Reported are object literals with a `then` property or method, classes with a `then`
/// method, and exported functions named `then`.
pub(crate) struct ThenableObject(RuleInfo);

impl ThenableObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "thenable-object",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an object, class or module defines a `then` method, so `await` and promises treat it as a promise",
        ))
    }
}

impl Default for ThenableObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThenableObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("then") {
            return;
        }
        for member in cx.nodes_of(PROPERTY).chain(cx.nodes_of(METHOD)) {
            let Some(name) = crate::syntax::member_name_token(member).filter(|t| t.text() == b"then") else {
                continue;
            };
            let owner = member.parent().map(tx0_syntax::SyntaxNode::kind);
            if owner == Some(OBJECT_EXPR)
                || (owner == Some(CLASS_BODY)
                    && member.kind() == METHOD
                    && member.child_token(tx0_ts::kind::STATIC_KW).is_none())
            {
                cx.report_span(
                    crate::syntax::token_span(name),
                    crate::symbol(member),
                    "a `then` member makes this object look like a promise to `await`",
                )
                .emit();
            }
        }
        for function in cx.nodes_of(FUNCTION_DECL) {
            if function.child_token(tx0_ts::kind::EXPORT_KW).is_some()
                && function.child(NAME).is_some_and(|n| n.text() == b"then")
            {
                cx.report(
                    function.child(NAME).unwrap_or(function),
                    "an exported `then` makes this module look like a promise to `await import()`",
                )
                .emit();
            }
        }
    }
}
