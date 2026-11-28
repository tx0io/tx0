use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, LITERAL};
use tx0_syntax::SyntaxNode;

use super::test_code::is_test_method;

/// Three tests that differ only in their numbers and strings repeat one test three times.
/// A parameterized test lists the cases as data and keeps one body to maintain.
///
/// Reported is every test method after the second whose body has the same tokens as two
/// others in its class, apart from the values of literals.
pub(crate) struct RepeatedTestShape(RuleInfo);

impl RepeatedTestShape {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-test-shape",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "several test methods of a class are the same code with different literals, which one parameterized test would cover",
        ))
    }
}

impl Default for RepeatedTestShape {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedTestShape {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let tests: Vec<_> = crate::decl::members(class).filter(|m| is_test_method(*m)).collect();
            if tests.len() < 3 {
                continue;
            }
            let shapes: Vec<Vec<u8>> = tests.iter().map(|t| shape(*t)).collect();
            for (i, test) in tests.iter().enumerate() {
                if shapes[i].len() < 8 {
                    continue;
                }
                let before = shapes[..i].iter().filter(|s| **s == shapes[i]).count();
                if before >= 2 {
                    found.push(*test);
                }
            }
        }
        for method in found {
            cx.report(
                method.child(tx0_java::kind::NAME).unwrap_or(method),
                "this test repeats the code of others with different values",
            )
            .emit();
        }
    }
}

/// The tokens of a method's body, with the text of literals left out.
fn shape(method: SyntaxNode<'_>) -> Vec<u8> {
    let Some(body) = crate::decl::body(method) else { return Vec::new() };
    let mut out = Vec::new();
    for token in body.tokens() {
        if token.parent().kind() == LITERAL {
            out.push(b'#');
        } else {
            out.extend_from_slice(token.text());
        }
        out.push(b' ');
    }
    out
}
