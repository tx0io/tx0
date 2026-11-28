use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;

/// Mockito is designed to read as `when(repo.find(1)).thenReturn(user)` and
/// `verify(repo).save(user)`. `Mockito.when` and `Mockito.verify` repeat the class name in
/// every line of a test.
///
/// Reported is a call of `when`, `verify`, `mock`, `spy`, `doReturn`, `doThrow` or
/// `doNothing` on `Mockito`.
pub(crate) struct QualifiedMockitoCall(RuleInfo);

impl QualifiedMockitoCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "qualified-mockito-call",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the core methods of Mockito are called through the class name, where static imports make stubbing and verification read as sentences",
        ))
    }
}

impl Default for QualifiedMockitoCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QualifiedMockitoCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in
            calls_named(cx, &["when", "verify", "mock", "spy", "doReturn", "doThrow", "doNothing"])
        {
            if call.receiver.is_some_and(|r| r.text() == b"Mockito") {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "a static import would drop the class name").emit();
        }
    }
}
