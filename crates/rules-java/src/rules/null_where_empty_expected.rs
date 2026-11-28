use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LAMBDA_EXPR, LITERAL, METHOD_DECL, NULL_KW, RETURN_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::decl::{return_type, simple_name};
use crate::scope::Scopes;
use crate::syntax::{calls_named, enclosing, unparen};
use crate::types::names_class;

/// `Optional` stands for a value that may be missing, so that callers need not check for
/// `null`. `Optional.of(null)` throws a `NullPointerException`, and a method declared to
/// return an `Optional` that returns `null` makes its callers fail on the very check the
/// type promised to spare them. `Optional.empty()` is the missing value.
pub(crate) struct NullWhereEmptyExpected(RuleInfo);

impl NullWhereEmptyExpected {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-where-empty-expected",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`null` is passed to `Optional.of` or returned where an `Optional` is declared",
        ))
    }
}

impl Default for NullWhereEmptyExpected {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullWhereEmptyExpected {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL, RETURN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found: Vec<(SyntaxNode<'_>, &str)> = Vec::new();
        for (expr, call) in calls_named(cx, &["of"]) {
            let optional = call.receiver.is_some_and(|r| names_class(&scopes, r, "java.util.Optional"));
            if optional && call.named("of") && call.arguments().next().is_some_and(is_null) {
                found.push((expr, "`Optional.of(null)` throws a `NullPointerException`"));
            }
        }
        for ret in cx.nodes_of(RETURN_STMT) {
            if !ret.first_child().is_some_and(is_null) {
                continue;
            }
            if enclosing(ret).any(|a| a.kind() == LAMBDA_EXPR) {
                continue;
            }
            let Some(method) = enclosing(ret).find(|a| a.kind() == METHOD_DECL) else { continue };
            let declared = return_type(method).filter(|t| simple_name(*t) == Some(b"Optional"));
            if declared.is_some_and(|t| crate::decl::names_type(&scopes, t, "java.util.Optional")) {
                found.push((ret, "this method returns `null` although it declares an `Optional`"));
            }
        }
        found.sort_by_key(|(n, _)| n.text_range().start);
        for (node, message) in found {
            cx.report(node, message).note("`Optional.empty()` stands for the missing value").emit();
        }
    }
}

fn is_null(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.first_token().is_some_and(|t| t.kind() == NULL_KW)
}
