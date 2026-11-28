use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{calls_named, one_line};
use crate::types::is_class;

/// `counter.equals(other)` on an `AtomicInteger`, `AtomicLong` or `AtomicBoolean` compares
/// identity: the atomic classes do not override `equals`, so two counters holding the same
/// number are not equal. `counter.get() == other.get()` compares the values.
pub(crate) struct AtomicEquals(RuleInfo);

impl AtomicEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "atomic-equals",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`equals` is called on an atomic number, which compares identity rather than values",
        ))
    }
}

impl Default for AtomicEquals {
    fn default() -> Self {
        Self::new()
    }
}

const ATOMICS: [&str; 3] = [
    "java.util.concurrent.atomic.AtomicInteger",
    "java.util.concurrent.atomic.AtomicLong",
    "java.util.concurrent.atomic.AtomicBoolean",
];

impl Rule for AtomicEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["equals"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for (expr, call) in calls_named(cx, &["equals"]) {
            if !call.named("equals") || call.arg_count() != 1 {
                continue;
            }
            let Some(receiver) = call.receiver else { continue };
            if !ATOMICS.iter().any(|q| is_class(&scopes, receiver, q)) {
                continue;
            }
            let text = one_line(cx, receiver);
            cx.report(expr, format!("`{text}.equals(...)` compares the identity of an atomic value"))
                .note("compare the results of `get()` instead")
                .emit();
        }
    }
}
