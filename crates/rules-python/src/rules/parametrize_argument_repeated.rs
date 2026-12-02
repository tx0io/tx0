use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, DECORATOR, FUNCTION_DEF, LIST_EXPR, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Args, callee};
use crate::scope::Scopes;
use crate::syntax::{string_value, unparen};

/// ```python
/// @pytest.mark.parametrize("value", [1, 2])
/// @pytest.mark.parametrize("value", [3, 4])
/// def test_value(value): ...
/// ```
/// pytest refuses to collect a test that is parametrized twice by the same argument: it
/// reports an error for the module instead of running the cases. Usually the second
/// decorator was copied from the first and meant to name another argument, or the cases
/// were meant to go into one list.
///
/// Reported is a `pytest.mark.parametrize` decorator of a function whose argument names,
/// given as a string literal with names separated by commas or as a list or tuple of
/// string literals, repeat a name of an earlier such decorator of the same function or
/// of the same decorator.
pub(crate) struct ParametrizeArgumentRepeated(RuleInfo);

impl ParametrizeArgumentRepeated {
    pub(crate) fn new() -> Self {
        Self(info(
            "parametrize-argument-repeated",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a test is parametrized twice by the same argument, which pytest refuses to collect",
        ))
    }
}

impl Default for ParametrizeArgumentRepeated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ParametrizeArgumentRepeated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF]).text(&["parametrize"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for def in cx.nodes_of(FUNCTION_DEF) {
            let calls: Vec<SyntaxNode<'_>> = def
                .children()
                .filter(|d| d.kind() == DECORATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .filter(|e| {
                    e.kind() == CALL_EXPR
                        && e.first_child().is_some_and(|c| c.text().ends_with(b"parametrize"))
                })
                .collect();
            if calls.is_empty() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            // Decorators apply from the bottom up; the one written higher repeats the lower.
            let mut seen: Vec<Vec<u8>> = Vec::new();
            for call in calls.into_iter().rev() {
                if callee(scopes, call).as_deref() != Some("pytest.mark.parametrize") {
                    continue;
                }
                let Some(argnames) = Args::of(call).and_then(|a| a.get(0, "argnames")) else { continue };
                let Some(names) = names(argnames) else { continue };
                let repeated =
                    names.iter().enumerate().find(|(at, n)| seen.contains(n) || names[..*at].contains(n));
                if let Some((_, name)) = repeated {
                    let name = String::from_utf8_lossy(name).into_owned();
                    cx.report(
                        argnames,
                        format!(
                            "the test is already parametrized by `{name}`, so pytest refuses to collect it"
                        ),
                    )
                    .note("give the cases in one `parametrize`, or name the argument this one was meant for")
                    .emit();
                }
                seen.extend(names);
            }
        }
    }
}

/// The argument names of a `parametrize`, if they are written as literals.
fn names(argnames: SyntaxNode<'_>) -> Option<Vec<Vec<u8>>> {
    let argnames = unparen(argnames);
    if argnames.kind() == LIST_EXPR || argnames.kind() == TUPLE_EXPR {
        return argnames.children().map(|item| string_value(item).map(|v| trim(&v.value).to_vec())).collect();
    }
    let value = string_value(argnames)?;
    Some(value.value.split(|&c| c == b',').map(trim).filter(|n| !n.is_empty()).map(<[u8]>::to_vec).collect())
}

fn trim(name: &[u8]) -> &[u8] {
    name.trim_ascii()
}
