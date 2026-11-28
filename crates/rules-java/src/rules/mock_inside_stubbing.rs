use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::ARG_LIST;

use super::support::calls_named;
use crate::syntax::Call;

/// Mockito tracks stubbing in progress. Creating a mock inside `thenReturn(...)`, and
/// stubbing it there, interrupts the stubbing of the outer call and fails with
/// `UnfinishedStubbingException`; even when it works, the nested setup is hard to read.
///
/// Reported is a call of `mock` as an argument of `thenReturn`.
pub(crate) struct MockInsideStubbing(RuleInfo);

impl MockInsideStubbing {
    pub(crate) fn new() -> Self {
        Self(info(
            "mock-inside-stubbing",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a mock is created inside `thenReturn`, in the middle of stubbing another call",
        ))
    }
}

impl Default for MockInsideStubbing {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MockInsideStubbing {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, _) in calls_named(cx, &["mock"]) {
            let inside = node
                .parent()
                .filter(|p| p.kind() == ARG_LIST)
                .and_then(tx0_syntax::SyntaxNode::parent)
                .and_then(Call::of)
                .is_some_and(|c| c.named("thenReturn"));
            if inside {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this mock is created in the middle of stubbing another call").emit();
        }
    }
}
