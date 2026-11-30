use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, ProjectFile, Rule};

use super::info;
use super::support::news_of;
use crate::syntax::{Call, unparen};

/// The capacity of a `HashMap` is the number of buckets, and it grows once three quarters
/// are used. `new HashMap<>(items.size())` therefore resizes before all items are in.
/// `HashMap.newHashMap(n)` and its siblings, since Java 19, size the table for `n`
/// entries.
///
/// Reported is `new HashMap`, `HashSet`, `LinkedHashMap` or `LinkedHashSet` whose one
/// argument is a call of `size()` or `length()`.
///
/// Files whose build file (`pom.xml`, `build.gradle` or `build.gradle.kts`) compiles for a
/// Java before 19 are left alone.
pub(crate) struct HashCapacityFromSize(RuleInfo);

impl HashCapacityFromSize {
    pub(crate) fn new() -> Self {
        Self(info(
            "hash-capacity-from-size",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a hash map or set is created with an element count as its capacity, which makes it resize before it holds that many",
        ))
    }
}

impl Default for HashCapacityFromSize {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for HashCapacityFromSize {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn project_file(&self) -> Option<ProjectFile> {
        Some(crate::version::BUILD_FILE)
    }

    fn check(&self, cx: &mut Context<'_>) {
        // `HashMap.newHashMap` came with Java 19.
        if crate::version::before(cx, 19) {
            return;
        }
        let mut found = Vec::new();
        for expr in news_of(cx, &["HashMap", "HashSet", "LinkedHashMap", "LinkedHashSet"]) {
            let Some(args) = expr.child(tx0_java::kind::ARG_LIST) else { continue };
            let mut items = args.children();
            let (Some(only), None) = (items.next(), items.next()) else { continue };
            let size = Call::of(unparen(only))
                .is_some_and(|c| (c.named("size") || c.named("length")) && c.arg_count() == 0);
            if size {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "a capacity equal to the element count resizes before it is reached").emit();
        }
    }
}
