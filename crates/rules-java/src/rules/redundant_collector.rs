use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `collect(Collectors.counting())` is `count()`, `collect(Collectors.minBy(c))` is
/// `min(c)`, `collect(Collectors.reducing(...))` is `reduce(...)`, and
/// `collect(Collectors.mapping(f, c))` is `map(f).collect(c)`. The collectors exist to be
/// nested inside others, such as `groupingBy`; at the top level the stream operation is
/// shorter.
///
/// Reported is `collect` given one of `counting`, `minBy`, `maxBy`, `reducing`, `mapping`,
/// `filtering`, `flatMapping`, `summingInt`, `summingLong`, `summingDouble`,
/// `averagingInt`, `averagingLong` or `averagingDouble` of `Collectors`.
pub(crate) struct RedundantCollector(RuleInfo);

impl RedundantCollector {
    pub(crate) fn new() -> Self {
        Self(info(
            "top-level-collector",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a stream is collected with a collector that only repeats a stream operation, such as `counting()` for `count()`",
        ))
    }
}

impl Default for RedundantCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantCollector {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let names = [
            "counting",
            "minBy",
            "maxBy",
            "reducing",
            "mapping",
            "filtering",
            "flatMapping",
            "summingInt",
            "summingLong",
            "summingDouble",
            "averagingInt",
            "averagingLong",
            "averagingDouble",
        ];
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["collect"]) {
            if call.arg_count() != 1 {
                continue;
            }
            let Some(inner) = call.arguments().next().map(unparen).and_then(Call::of) else { continue };
            let collectors = inner.receiver.is_some_and(|r| r.text() == b"Collectors");
            if let Some(name) = names.iter().find(|n| inner.named(n)).filter(|_| collectors) {
                found.push((node, *name));
            }
        }
        for (node, name) in found {
            cx.report(node, format!("`{name}` at the top level repeats a stream operation")).emit();
        }
    }
}
