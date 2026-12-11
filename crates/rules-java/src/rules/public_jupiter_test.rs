use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{CLASS_DECL, EXTENDS_CLAUSE, IMPLEMENTS_CLAUSE, MODIFIERS, PUBLIC_KW};
use tx0_syntax::SyntaxNode;

use super::test_code::{imports_from, test_methods};

/// `JUnit` 5 finds test methods that are package-private, so `public` on them only widens
/// their visibility for no reader.
///
/// Reported is a public test method in a file that imports `org.junit.jupiter`. The fix
/// removes `public`.
pub(crate) struct PublicJupiterTest(RuleInfo);

impl PublicJupiterTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "public-jupiter-test",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a JUnit 5 test method is public, which JUnit 5 does not need",
        ))
    }
}

impl Default for PublicJupiterTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PublicJupiterTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !imports_from(cx, "org.junit.jupiter") {
            return;
        }
        let mut found = Vec::new();
        for method in test_methods(cx) {
            if let Some(keyword) =
                method.child(MODIFIERS).and_then(|m| m.child_tokens().find(|t| t.kind() == PUBLIC_KW))
            {
                let after = keyword.next_token().map_or(keyword.text_range().end, |n| n.text_range().start);
                found.push((keyword, after, may_override(method)));
            }
        }
        for (keyword, after, may_override) in found {
            let range = keyword.text_range();
            let edit = Edit { span: Span::new(range.start, after), replacement: String::new() };
            let symbol = crate::symbol(keyword.parent());
            cx.report_span(
                Span::new(range.start, range.end),
                symbol,
                "JUnit 5 does not need test methods to be public",
            )
            // An override of a public method must stay public, or the class does not compile.
            .fix(
                if may_override { Applicability::Unsafe } else { Applicability::Safe },
                "remove public",
                vec![edit],
            )
            .emit();
        }
    }
}

/// Whether the method may override a method of a supertype: it says `@Override`, or its
/// class extends or implements something.
fn may_override(method: SyntaxNode<'_>) -> bool {
    crate::decl::annotated(method, "Override")
        || method.ancestors().find(|a| a.kind() == CLASS_DECL).is_none_or(|class| {
            class.child(EXTENDS_CLAUSE).is_some() || class.child(IMPLEMENTS_CLAUSE).is_some()
        })
}
