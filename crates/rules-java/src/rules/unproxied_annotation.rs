use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{METHOD_DECL, PRIVATE_KW, STATIC_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_simple_name, annotations_named};
use super::info;
use crate::decl;

/// Spring applies `@Transactional`, `@Async`, `@Cacheable` and the like through a proxy
/// that wraps calls coming from other beans. A proxy can only override methods that a
/// subclass could override, so on a `private` or `static` method the annotation does
/// nothing: the method runs without a transaction, synchronously or uncached, as the
/// Spring documentation on proxying explains.
///
/// Reported is one of `@Transactional`, `@Async`, `@Cacheable`, `@CachePut`,
/// `@CacheEvict` and `@Retryable` on a private or static method.
pub(crate) struct UnproxiedAnnotation(RuleInfo);

impl UnproxiedAnnotation {
    pub(crate) fn new() -> Self {
        Self(info(
            "unproxied-annotation",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a transaction, async or cache annotation sits on a private or static method, where a proxy cannot apply it",
        ))
    }
}

impl Default for UnproxiedAnnotation {
    fn default() -> Self {
        Self::new()
    }
}

const PROXIED: [&str; 6] = ["Transactional", "Async", "Cacheable", "CachePut", "CacheEvict", "Retryable"];

impl Rule for UnproxiedAnnotation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for method in cx.nodes_of(METHOD_DECL) {
            let what = if decl::has_modifier(method, PRIVATE_KW) {
                "private"
            } else if decl::has_modifier(method, STATIC_KW) {
                "static"
            } else {
                continue;
            };
            for annotation in annotations_named(method, &PROXIED) {
                found.push((annotation, what));
            }
        }
        for (annotation, what) in found {
            let name = annotation_simple_name(annotation).map(String::from_utf8_lossy).unwrap_or_default();
            cx.report(
                annotation,
                format!("`@{name}` has no effect on a {what} method, which a proxy cannot wrap"),
            )
            .emit();
        }
    }
}
