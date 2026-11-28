use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ARG_LIST, CLASS_BODY, LAMBDA_EXPR, METHOD_CALL, NEW_EXPR};

use crate::syntax::Call;

/// An `AssertionError` thrown in another thread ends that thread, not the test: the test
/// passes unless it collects the failure itself.
///
/// Reported is a call of `fail` or of a method whose name starts with `assert`, in a lambda
/// or anonymous class passed to `new Thread(...)` or to `execute`, in files that import a
/// test framework.
pub(crate) struct AssertionInThread(RuleInfo);

impl AssertionInThread {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertion-in-thread",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an assertion runs in code given to a new thread or an executor, where its failure never reaches the test",
        ))
    }
}

impl Default for AssertionInThread {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertionInThread {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !["org.junit", "org.testng", "org.assertj"].iter().any(|p| super::test_code::imports_from(cx, p)) {
            return;
        }
        let mut found = Vec::new();
        for call_node in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(call_node) else { continue };
            if !(call.named("fail") || call.name.text().starts_with(b"assert")) {
                continue;
            }
            let Some(task) = call_node.ancestors().find(|a| {
                a.kind() == LAMBDA_EXPR
                    || (a.kind() == CLASS_BODY && a.parent().is_some_and(|p| p.kind() == NEW_EXPR))
            }) else {
                continue;
            };
            let task = if task.kind() == CLASS_BODY { task.parent().unwrap_or(task) } else { task };
            let Some(args) = task.parent().filter(|p| p.kind() == ARG_LIST) else { continue };
            let Some(owner) = args.parent() else { continue };
            let threaded = (owner.kind() == NEW_EXPR
                && owner.child(tx0_java::kind::CLASS_TYPE).and_then(crate::decl::simple_name)
                    == Some(b"Thread"))
                || Call::of(owner).is_some_and(|c| c.named("execute"));
            if threaded {
                found.push(call_node);
            }
        }
        for call in found {
            cx.report(call, "a failure here ends another thread, not the test").emit();
        }
    }
}
