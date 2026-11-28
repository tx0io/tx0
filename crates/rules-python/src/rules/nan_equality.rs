use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BANG_EQ, CALL_EXPR, COMPARE_EXPR, EQ_EQ};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{Element, SyntaxNode};

use super::info;
use crate::api::{Args, guess, qualified};
use crate::scope::Scopes;
use crate::syntax::{string_value, unparen};

/// `x == float("nan")`, `value != math.nan`: NaN is unequal to every value, itself
/// included, so `==` with it is always false and `!=` always true. `math.isnan` or
/// `numpy.isnan` test for it.
///
/// Recognized are `float("nan")` in any case, and `math.nan`, `numpy.nan`, `numpy.NaN`,
/// `numpy.NAN` and `torch.nan`.
pub(crate) struct NanEquality(RuleInfo);

impl NanEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "nan-equality",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a value is compared with NaN using `==` or `!=`",
        ))
    }
}

impl Default for NanEquality {
    fn default() -> Self {
        Self::new()
    }
}

const NAN: &[&str] = &["math.nan", "numpy.nan", "numpy.NaN", "numpy.NAN", "torch.nan", "cmath.nan"];

impl Rule for NanEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[COMPARE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for compare in cx.nodes_of(COMPARE_EXPR) {
            let elements: Vec<Element<'_>> = compare.elements().collect();
            for (at, element) in elements.iter().enumerate() {
                let Element::Token(op) = *element else { continue };
                let always = match op.kind() {
                    k if k == EQ_EQ => "false",
                    k if k == BANG_EQ => "true",
                    _ => continue,
                };
                let left = elements[..at].iter().rev().find_map(|e| e.into_node());
                let right = elements[at + 1..].iter().find_map(|e| e.into_node());
                let maybe = |n: SyntaxNode<'_>| looks_nan(cx, n);
                if !left.into_iter().chain(right).any(maybe) {
                    continue;
                }
                let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
                if !left.into_iter().chain(right).any(|n| is_nan(scopes, n)) {
                    continue;
                }
                cx.report(compare, format!("a comparison with NaN using `==` or `!=` is always {always}"))
                    .note("use `math.isnan` to test for NaN")
                    .emit();
            }
        }
    }
}

fn looks_nan(cx: &Context<'_>, node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    if node.kind() == CALL_EXPR {
        return node.first_child().is_some_and(|c| c.text() == b"float");
    }
    guess(cx, node).is_some_and(|g| NAN.contains(&g.as_str()))
}

fn is_nan(scopes: &Scopes<'_>, node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    if node.kind() == CALL_EXPR {
        let Some(callee) = node.first_child() else { return false };
        let Some(arg) = Args::of(node).and_then(|a| a.positional.first().copied()) else { return false };
        return scopes.builtin(callee) == Some("float")
            && string_value(unparen(arg)).is_some_and(|v| v.value.trim_ascii().eq_ignore_ascii_case(b"nan"));
    }
    qualified(scopes, node).is_some_and(|q| NAN.contains(&q.as_str()))
}
