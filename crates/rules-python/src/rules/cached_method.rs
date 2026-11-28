use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::FUNCTION_DEF;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::api::qualified;
use crate::defs::{class_of, decorated_with, decorators};
use crate::metrics::{name_of, name_span};
use crate::scope::Scopes;

/// `@functools.lru_cache` on a method: the cache belongs to the function, not to the
/// instance, and keeps every `self` it has seen as part of a key, so instances are never
/// freed while the class exists. `functools.cached_property`, or a cache stored on the
/// instance, ties the cached values to the instance.
///
/// Static and class methods are left alone, since they hold no instance.
pub(crate) struct CachedMethod(RuleInfo);

impl CachedMethod {
    pub(crate) fn new() -> Self {
        Self(info(
            "cached-method",
            Tier::Recommended,
            Level::Warning,
            &["bug", "performance"],
            "a method is cached with `functools.lru_cache` or `cache`, which keeps every instance alive",
        ))
    }
}

impl Default for CachedMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CachedMethod {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FUNCTION_DEF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for def in cx.nodes_of(FUNCTION_DEF) {
            if !decorated_with(def, &["lru_cache", "cache"]) || class_of(def).is_none() {
                continue;
            }
            if decorated_with(def, &["staticmethod", "classmethod"]) {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let Some(cache) = decorators(def)
                .filter_map(|d| qualified(scopes, d))
                .find(|q| q == "functools.lru_cache" || q == "functools.cache")
            else {
                continue;
            };
            let name = name_of(def);
            cx.report_span(
                name_span(def),
                crate::symbol(def),
                format!("`{cache}` on the method `{name}` keeps every instance it is called on alive"),
            )
            .note("use `functools.cached_property`, or keep the cache on the instance")
            .emit();
        }
    }
}
