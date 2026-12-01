use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::EXPR_STMT;
use tx0_rule::{Context, Rule};

use crate::syntax::Call;

use super::info;

/// `Assert.ThrowsAsync` and its relatives return a task that fails when the expected
/// exception is not thrown. Without `await`, the test returns at once and passes whatever the
/// code does.
///
/// Reported are the assertions of `xUnit` and `MSTest` (`Assert.ThrowsAsync`,
/// `Assert.ThrowsAnyAsync`, `Assert.ThrowsExceptionAsync`, `Record.ExceptionAsync`), of
/// `Shouldly` (`Should.ThrowAsync`, `ShouldThrowAsync`, `ShouldNotThrowAsync`) and of
/// `FluentAssertions` (`.Should().ThrowAsync()` and its relatives), and `Assert.ThatAsync`.
/// In `NUnit`, `Assert.ThrowsAsync` and `Assert.CatchAsync` wait for the task themselves and
/// return the exception, so they are left alone in files that use `NUnit` and not `xUnit` or
/// `MSTest`.
pub(crate) struct UnawaitedThrowsAssertion(RuleInfo);

impl UnawaitedThrowsAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "unawaited-throws-assertion",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`Assert.ThrowsAsync` is called without `await`, so the test ends before the assertion is checked",
        ))
    }
}

impl Default for UnawaitedThrowsAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnawaitedThrowsAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["Async"]) {
            return;
        }
        let nunit = nunit(cx.text());
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(call) = stmt.first_child().and_then(Call::of) else { continue };
            let name = call.name.text();
            let receiver = call.receiver.map(tx0_syntax::SyntaxNode::text).unwrap_or_default();
            let assert = receiver.ends_with(b"Assert");
            let assertion = match name {
                b"ThrowsAsync" | b"CatchAsync" if assert => !nunit,
                b"ThrowsAnyAsync" | b"ThrowsExceptionAsync" | b"ThatAsync" => assert,
                b"RecordExceptionAsync" | b"ExceptionAsync" => receiver.ends_with(b"Record"),
                // Shouldly.
                b"ThrowAsync" if receiver == b"Should" => true,
                b"ShouldThrowAsync" | b"ShouldNotThrowAsync" => true,
                // FluentAssertions.
                b"ThrowAsync"
                | b"ThrowExactlyAsync"
                | b"NotThrowAsync"
                | b"NotThrowAfterAsync"
                | b"CompleteWithinAsync" => receiver.ends_with(b"Should()"),
                _ => false,
            };
            if assertion {
                let shown = String::from_utf8_lossy(name).into_owned();
                cx.report(call.node, format!("`{shown}` is not awaited, so it never fails the test")).emit();
            }
        }
    }
}

/// Whether a file uses `NUnit`, by its `using` or its test attributes, and not `xUnit` or `MSTest`.
pub(super) fn nunit(text: &str) -> bool {
    let other = ["using Xunit", "Microsoft.VisualStudio.TestTools", "[Fact", "[Theory", "[TestMethod"];
    let ours = ["using NUnit", "[TestFixture", "[Test]", "[TestCase", "[Test,"];
    ours.iter().any(|w| text.contains(w)) && !other.iter().any(|w| text.contains(w))
}
