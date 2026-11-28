use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    BANG_EQ, CALL_EXPR, COMPARE_EXPR, EQ_EQ, FALSE_KW, IN_KW, IS_KW, KEYWORD_ARG, LITERAL, NAME, NONE_KW,
    NOT_KW, TRUE_KW,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use crate::api::{arguments, method_call};

use super::info;

/// `self.assertTrue(a == b)` fails with "False is not true" and hides both values;
/// `self.assertEqual(a, b)` shows them. The same holds for `in`, `is`, `is None` and
/// `isinstance`, which have `assertIn`, `assertIs`, `assertIsNone`, `assertIsInstance` and
/// their negations, and for `assertEqual(x, None)` and `assertEqual(x, True)`.
pub(crate) struct VagueTestAssertion(RuleInfo);

impl VagueTestAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "vague-test-assertion",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`assertTrue` or `assertFalse` tests a comparison that a specific assertion would report better",
        ))
    }
}

impl Default for VagueTestAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VagueTestAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method)) = method_call(call) else { continue };
            if receiver.kind() != NAME || receiver.text() != b"self" {
                continue;
            }
            let args: Vec<_> = arguments(call).into_iter().filter(|a| a.kind() != KEYWORD_ARG).collect();
            let better = match method {
                b"assertTrue" | b"assertFalse" => {
                    args.first().and_then(|a| specific(*a, method == b"assertTrue"))
                }
                b"assertEqual" => args.get(1).and_then(|a| literal_assert(*a)),
                _ => None,
            };
            if let Some(better) = better {
                let old = String::from_utf8_lossy(method).into_owned();
                cx.report(call, format!("`{better}` reports both values where `{old}` does not")).emit();
            }
        }
    }
}

/// The specific assertion for testing `expr` to be true (or false).
fn specific(expr: SyntaxNode<'_>, positive: bool) -> Option<&'static str> {
    if expr.kind() == tx0_python::kind::CALL_EXPR
        && expr.first_child().is_some_and(|c| c.text() == b"isinstance")
    {
        return Some(if positive { "assertIsInstance" } else { "assertNotIsInstance" });
    }
    if expr.kind() != COMPARE_EXPR {
        return None;
    }
    let ops: Vec<_> = expr.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
    let none = expr
        .children()
        .last()
        .is_some_and(|r| r.kind() == LITERAL && r.first_token().is_some_and(|t| t.kind() == NONE_KW));
    let flip = |yes: &'static str, no: &'static str| if positive { yes } else { no };
    Some(match ops.as_slice() {
        [k] if *k == EQ_EQ => flip("assertEqual", "assertNotEqual"),
        [k] if *k == BANG_EQ => flip("assertNotEqual", "assertEqual"),
        [k] if *k == IN_KW => flip("assertIn", "assertNotIn"),
        [a, b] if *a == NOT_KW && *b == IN_KW => flip("assertNotIn", "assertIn"),
        [k] if *k == IS_KW && none => flip("assertIsNone", "assertIsNotNone"),
        [k] if *k == IS_KW => flip("assertIs", "assertIsNot"),
        [a, b] if *a == IS_KW && *b == NOT_KW && none => flip("assertIsNotNone", "assertIsNone"),
        [a, b] if *a == IS_KW && *b == NOT_KW => flip("assertIsNot", "assertIs"),
        _ => return None,
    })
}

/// The assertion for `assertEqual(x, literal)` with `None`, `True` or `False`.
fn literal_assert(expr: SyntaxNode<'_>) -> Option<&'static str> {
    let token = expr.first_token().filter(|_| expr.kind() == LITERAL)?;
    match token.kind() {
        k if k == NONE_KW => Some("assertIsNone"),
        k if k == TRUE_KW => Some("assertTrue"),
        k if k == FALSE_KW => Some("assertFalse"),
        _ => None,
    }
}
