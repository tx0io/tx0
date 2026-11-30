use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ATTRIBUTE, ATTRIBUTE_ARG, ATTRIBUTE_ARGS, ATTRIBUTE_LIST, IDENT, METHOD_DECL, MODIFIERS, NAME, NAMED_TYPE,
};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{bool_value, name_text};
use crate::types::{type_child, type_text};

/// A WCF operation marked `[OperationContract(IsOneWay = true)]` sends no reply, so it cannot
/// return a value; the service fails to start with an `InvalidOperationException` when its
/// contract declares one. A one-way operation returns `void`, or in its asynchronous forms
/// `IAsyncResult` or a plain `Task`.
pub(crate) struct OneWayOperationReturnsValue(RuleInfo);

impl OneWayOperationReturnsValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "one-way-operation-returns-value",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a one-way service operation declares a return value, which the service host rejects",
        ))
    }
}

impl Default for OneWayOperationReturnsValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OneWayOperationReturnsValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(METHOD_DECL) {
            if !one_way(decl) {
                continue;
            }
            let returns = type_child(decl).map(type_text).unwrap_or_default();
            // The asynchronous forms of an operation return `IAsyncResult` or `Task`.
            let asynchronous =
                matches!(returns.rsplit('.').next(), Some("IAsyncResult" | "Task" | "ValueTask"));
            if returns == "void" || returns.is_empty() || asynchronous {
                continue;
            }
            cx.report(
                decl.child(NAME).unwrap_or(decl),
                format!("one-way operation `{}` returns `{returns}`", name_text(decl)),
            )
            .note("a one-way operation sends no reply; return `void` or drop `IsOneWay`")
            .emit();
        }
    }
}

/// Whether a method is marked `[OperationContract(IsOneWay = true)]`.
fn one_way(decl: SyntaxNode<'_>) -> bool {
    decl.child(MODIFIERS)
        .into_iter()
        .flat_map(SyntaxNode::children)
        .filter(|l| l.kind() == ATTRIBUTE_LIST)
        .flat_map(SyntaxNode::children)
        .filter(|a| a.kind() == ATTRIBUTE)
        .filter(|a| {
            a.child(NAMED_TYPE)
                .and_then(|t| t.child_tokens().filter(|t| t.kind() == IDENT).last())
                .is_some_and(|t| {
                    t.text() == b"OperationContract" || t.text() == b"OperationContractAttribute"
                })
        })
        .flat_map(|a| a.child(ATTRIBUTE_ARGS).into_iter().flat_map(SyntaxNode::children))
        .filter(|arg| arg.kind() == ATTRIBUTE_ARG)
        .any(|arg| {
            arg.child_tokens().any(|t| t.kind() == IDENT && t.text() == b"IsOneWay")
                && arg.first_child().and_then(bool_value) == Some(true)
        })
}
