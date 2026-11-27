use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{BINARY_EXPR, OR_KW};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use crate::calls::{method_call, only_argument};
use crate::metrics::boolean_op;
use crate::syntax::{same_tokens, unparen};

use super::info;

/// `name.startswith("a") or name.startswith("b")` calls the method twice; both methods take
/// a tuple of prefixes or suffixes: `name.startswith(("a", "b"))`. Reported are chains of
/// `or` with at least two calls of the same method on the same expression, each with one
/// argument.
pub(crate) struct RepeatedPrefixTest(RuleInfo);

impl RepeatedPrefixTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-prefix-test",
            Tier::Strict,
            Level::Note,
            &["style"],
            "`startswith` or `endswith` is called several times on one value, joined with `or`",
        ))
    }
}

impl Default for RepeatedPrefixTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedPrefixTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            if boolean_op(expr) != Some(OR_KW) || expr.parent().and_then(boolean_op) == Some(OR_KW) {
                continue;
            }
            let mut operands = Vec::new();
            flatten(expr, &mut operands);
            let calls: Vec<(SyntaxNode<'_>, &[u8])> = operands
                .iter()
                .filter_map(|o| method_call(*o).filter(|_| only_argument(*o).is_some()))
                .filter(|(_, name)| *name == b"startswith" || *name == b"endswith")
                .collect();
            let repeated = calls.iter().enumerate().find_map(|(at, (receiver, name))| {
                calls[at + 1..].iter().any(|(r, n)| n == name && same_tokens(*r, *receiver)).then_some(*name)
            });
            if let Some(name) = repeated {
                let name = String::from_utf8_lossy(name).into_owned();
                cx.report(expr, format!("`{name}` is called several times on one value; it accepts a tuple"))
                    .emit();
            }
        }
    }
}

/// The operands of a chain of `or`, without parentheses.
fn flatten<'a>(expr: SyntaxNode<'a>, out: &mut Vec<SyntaxNode<'a>>) {
    for child in expr.children() {
        let child = unparen(child);
        if boolean_op(child) == Some(OR_KW) {
            flatten(child, out);
        } else {
            out.push(child);
        }
    }
}
