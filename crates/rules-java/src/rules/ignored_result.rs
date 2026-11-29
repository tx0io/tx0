use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    ANNOTATION, ARG_LIST, ELEMENT_VALUE_PAIR, EXPR_STMT, LAMBDA_EXPR, METHOD_CALL, METHOD_DECL, MODIFIERS,
    NAME_TOKENS, SWITCH_EXPR, SWITCH_RULE,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, in_try_with_catch, recovered};
use crate::types::{STRING, Type, names_class, type_of};

/// `name.trim();` as a statement does nothing: strings, `BigDecimal` and `BigInteger`
/// cannot be changed, and their methods return a new value instead, which is dropped here.
/// The call was meant to be `name = name.trim();`.
///
/// Only receivers whose type is known to be one of these classes are reported, and only
/// methods that compute a new value from it. The value of a rule of a switch expression,
/// `case A -> s.trim();`, is used. A test may make such a call only to see it throw, so
/// calls are left alone inside a `try` block that catches something, in a lambda passed to a
/// method such as `assertThrows`, and in a method whose annotation expects an exception, as
/// `@Test(expected = ...)`.
pub(crate) struct IgnoredResult(RuleInfo);

impl IgnoredResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "ignored-result",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the result of a method of an immutable value is not used",
        ))
    }
}

impl Default for IgnoredResult {
    fn default() -> Self {
        Self::new()
    }
}

const STRING_METHODS: [&str; 17] = [
    "concat",
    "formatted",
    "indent",
    "repeat",
    "replace",
    "replaceAll",
    "replaceFirst",
    "strip",
    "stripIndent",
    "stripLeading",
    "stripTrailing",
    "substring",
    "toLowerCase",
    "toUpperCase",
    "translateEscapes",
    "trim",
    "toCharArray",
];

const NUMBER_METHODS: [&str; 30] = [
    "abs",
    "add",
    "and",
    "andNot",
    "divide",
    "divideToIntegralValue",
    "gcd",
    "max",
    "min",
    "mod",
    "modInverse",
    "modPow",
    "movePointLeft",
    "movePointRight",
    "multiply",
    "negate",
    "not",
    "or",
    "plus",
    "pow",
    "remainder",
    "round",
    "scaleByPowerOfTen",
    "setScale",
    "shiftLeft",
    "shiftRight",
    "sqrt",
    "stripTrailingZeros",
    "subtract",
    "xor",
];

impl Rule for IgnoredResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = stmt.first_child().filter(|e| e.kind() == METHOD_CALL) else { continue };
            if is_switch_value(stmt) {
                continue;
            }
            let Some(call) = Call::of(expr) else { continue };
            let Some(receiver) = call.receiver else { continue };
            let Ok(name) = std::str::from_utf8(call.name.text()) else { continue };
            // Every method below is in one of these lists.
            if !(matches!(name, "format" | "valueOf" | "join")
                || STRING_METHODS.contains(&name)
                || NUMBER_METHODS.contains(&name))
            {
                continue;
            }
            let class = if names_class(&scopes, receiver, "java.lang.String") {
                matches!(name, "format" | "valueOf" | "join").then_some("String")
            } else {
                match type_of(&scopes, receiver) {
                    Some(t) if t == STRING && STRING_METHODS.contains(&name) => Some("String"),
                    Some(Type::Class("java.math.BigDecimal")) if NUMBER_METHODS.contains(&name) => {
                        Some("BigDecimal")
                    }
                    Some(Type::Class("java.math.BigInteger")) if NUMBER_METHODS.contains(&name) => {
                        Some("BigInteger")
                    }
                    _ => None,
                }
            };
            let Some(class) = class else { continue };
            if in_try_with_catch(stmt) || expects_throw(stmt) || recovered(stmt) {
                continue;
            }
            cx.report(expr, format!("the result of `{name}` is not used"))
                .note(format!("a `{class}` cannot be changed; `{name}` returns a new value instead"))
                .emit();
        }
    }
}

/// Whether an expression statement is the value of a rule of a switch expression, as in
/// `case A -> s.trim();`, where the result is used.
fn is_switch_value(stmt: SyntaxNode<'_>) -> bool {
    stmt.parent()
        .filter(|r| r.kind() == SWITCH_RULE)
        .and_then(SyntaxNode::parent)
        .and_then(SyntaxNode::parent)
        .is_some_and(|s| s.kind() == SWITCH_EXPR)
}

/// Whether a statement is in a lambda passed to a method whose name mentions throwing, as
/// `assertThrows`, or in a method annotated with an `expected` or `expectedExceptions`
/// element, as tests that expect an exception are.
fn expects_throw(stmt: SyntaxNode<'_>) -> bool {
    stmt.ancestors().any(|a| {
        if a.kind() == LAMBDA_EXPR {
            let call = a.parent().filter(|p| p.kind() == ARG_LIST).and_then(SyntaxNode::parent);
            return call.and_then(Call::of).is_some_and(|c| {
                let name = String::from_utf8_lossy(c.name.text()).to_ascii_lowercase();
                name.contains("throw")
            });
        }
        a.kind() == METHOD_DECL
            && a.child(MODIFIERS).is_some_and(|m| {
                m.children().filter(|n| n.kind() == ANNOTATION).flat_map(SyntaxNode::descendants).any(|n| {
                    n.kind() == ELEMENT_VALUE_PAIR
                        && n.first_token().is_some_and(|t| {
                            NAME_TOKENS.contains(t.kind())
                                && (t.text() == b"expected" || t.text() == b"expectedExceptions")
                        })
                })
            })
    })
}
