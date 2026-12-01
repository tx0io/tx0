use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_python::kind::{ASSERT_STMT, STRING_LIT, TUPLE_EXPR};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;

/// `assert (x > 0, "x must be positive")`: the parentheses make the condition and the
/// message one tuple, and a tuple that is not empty is always true, so the assertion never
/// fails. `CPython` warns about it when it compiles it.
///
/// For a pair whose second element is a string, the fix removes the parentheses so that it
/// becomes the message. It is unsafe, since the assertion then starts to check its
/// condition. A pair with another second element, as `assert (status, 422)`, may have
/// meant a comparison, `assert status == 422`, so no fix guesses there.
pub(crate) struct AssertTuple(RuleInfo);

impl AssertTuple {
    pub(crate) fn new() -> Self {
        Self(info(
            "assert-tuple",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an assertion tests a tuple, which is always true",
        ))
    }
}

impl Default for AssertTuple {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertTuple {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSERT_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSERT_STMT) {
            let Some(test) = stmt.first_child().filter(|n| n.kind() == TUPLE_EXPR) else { continue };
            let elements: Vec<SyntaxNode<'_>> = test.children().collect();
            if elements.is_empty() {
                continue;
            }
            let fixed = match elements.as_slice() {
                [condition, message] if stmt.children().count() == 1 && message.kind() == STRING_LIT => {
                    // Without the parentheses, a part that spans lines needs its own, and
                    // `assert(` needs a space so that `assert` stays a keyword.
                    let part = |n: SyntaxNode<'_>| {
                        let written = cx.text_of(n);
                        if written.contains('\n') { format!("({written})") } else { written.to_owned() }
                    };
                    let start = test.text_range().start as usize;
                    let spaced = cx.text()[..start].ends_with(|c: char| c.is_whitespace());
                    let space = if spaced { "" } else { " " };
                    Some(format!("{space}{}, {}", part(*condition), part(*message)))
                }
                _ => None,
            };
            let note = if fixed.is_some() || elements.len() != 2 {
                "without the parentheses, the second element would be the message"
            } else {
                "without the parentheses, the second element would be the message; to compare, write `==`"
            };
            let mut report = cx
                .report(test, "this assertion never fails, since a tuple that is not empty is true")
                .note(note);
            if let Some(fixed) = fixed {
                report =
                    report.fix(Applicability::Unsafe, "remove the parentheses", vec![replace(test, fixed)]);
            }
            report.emit();
        }
    }
}
