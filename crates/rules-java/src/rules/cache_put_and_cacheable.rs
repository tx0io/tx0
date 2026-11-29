use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::METHOD_DECL;

use super::facts::annotations_named;

/// `@Cacheable` skips the method when the cache holds a value, and `@CachePut` always runs
/// it to refresh the cache. On one method they contradict each other, and the Spring
/// documentation warns against combining them.
///
/// Reported is a method annotated with both.
pub(crate) struct CachePutAndCacheable(RuleInfo);

impl CachePutAndCacheable {
    pub(crate) fn new() -> Self {
        Self(info(
            "cache-put-and-cacheable",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a method is both @Cacheable and @CachePut, which ask for opposite things",
        ))
    }
}

impl Default for CachePutAndCacheable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CachePutAndCacheable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let put = annotations_named(method, &["CachePut"]);
            if !put.is_empty() && !annotations_named(method, &["Cacheable"]).is_empty() {
                found.push((put[0], "`@CachePut` and `@Cacheable` on one method contradict each other"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
