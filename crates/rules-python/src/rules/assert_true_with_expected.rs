use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    CALL_EXPR, DICT_EXPR, FALSE_KW, FLOAT, INT, LIST_EXPR, LITERAL, NAME, SET_EXPR, TRUE_KW, TUPLE_EXPR,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, method_call};
use crate::syntax::unparen;

/// `self.assertTrue(len(items), 3)` passes whenever `items` is not empty: the second
/// argument of `assertTrue` and `assertFalse` is the message shown on failure, not a
/// value to compare with. `assertEqual(len(items), 3)` was meant.
///
/// Reported is a call of `assertTrue` or `assertFalse` on `self` whose second argument,
/// given by position, is a number, `True`, `False`, or a list, tuple, set or dict
/// display, none of which is a message.
pub(crate) struct AssertTrueWithExpected(RuleInfo);

impl AssertTrueWithExpected {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-true-with-expected",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`assertTrue` or `assertFalse` is given an expected value as its message, so it compares nothing",
        ))
    }
}

impl Default for AssertTrueWithExpected {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertTrueWithExpected {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR]).text(&["assertTrue(", "assertFalse("])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((receiver, method)) = method_call(call) else { continue };
            let instead = match method {
                b"assertTrue" => "assertEqual",
                b"assertFalse" => "assertNotEqual",
                _ => continue,
            };
            if receiver.kind() != NAME || receiver.text() != b"self" {
                continue;
            }
            let Some(args) = Args::of(call) else { continue };
            let Some(expected) = args.positional.get(1).copied() else { continue };
            if !value_literal(unparen(expected)) {
                continue;
            }
            let method = String::from_utf8_lossy(method).into_owned();
            let text = cx.one_line(expected);
            cx.report(
                expected,
                format!(
                    "`{text}` is taken as the failure message of `{method}`, not as a value to compare with"
                ),
            )
            .note(format!("to compare, use `{instead}`"))
            .emit();
        }
    }
}

/// Whether an expression is a literal that cannot be meant as a message.
fn value_literal(expr: SyntaxNode<'_>) -> bool {
    match expr.kind() {
        k if k == LITERAL => {
            expr.first_token().is_some_and(|t| [INT, FLOAT, TRUE_KW, FALSE_KW].contains(&t.kind()))
        }
        k => [LIST_EXPR, TUPLE_EXPR, SET_EXPR, DICT_EXPR].contains(&k),
    }
}
