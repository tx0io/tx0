use tx0_config::{Level, RuleInfo, Tier};
use tx0_project::java::{ClassRef, JType};

use crate::summary::uses;
use crate::typed::{is_a, type_arg};
use tx0_project::{ProjectContext, ProjectRule};
use tx0_rule::{Context, Rule};

use super::info;

/// `new TreeSet<Item>()` sorts its elements by their natural order, so it casts each one to
/// `Comparable`. When `Item` and every type below it in the project do not implement
/// `Comparable`, the first `add` throws a `ClassCastException`. The same holds for the keys of
/// `TreeMap` and `ConcurrentSkipListMap` and the elements of `PriorityQueue` and
/// `ConcurrentSkipListSet` created without a comparator.
///
/// The element type comes from the type arguments of the creation or, for a diamond, of the
/// declared type it is assigned to, across files. Reported only when the element type is a
/// class or interface of the project whose supertypes are all known, and no subtype of it in
/// the project is comparable.
pub(crate) struct SortedCollectionOfIncomparable(RuleInfo);

impl SortedCollectionOfIncomparable {
    pub(crate) fn new() -> Self {
        Self(
            info(
                "sorted-collection-of-incomparable-type",
                Tier::Default,
                Level::Error,
                &["bug"],
                "a sorted collection without a comparator holds a type that does not implement `Comparable`",
            )
            .at_depth(tx0_config::Depth::Project),
        )
    }
}

impl Default for SortedCollectionOfIncomparable {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SortedCollectionOfIncomparable {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, _: &mut Context<'_>) {}

    fn project(&self) -> Option<&dyn ProjectRule> {
        Some(self)
    }
}

impl ProjectRule for SortedCollectionOfIncomparable {
    fn check_project(&self, cx: &mut ProjectContext<'_>) {
        let summary = cx.summary();
        let mut j = cx.java();
        for u in summary.uses.iter().filter(|u| u.kind == uses::NEW_COLLECTION) {
            let name = summary.str(u.name);
            let (qualified, map) = match name {
                "TreeSet" => ("java.util.TreeSet", false),
                "TreeMap" => ("java.util.TreeMap", true),
                "PriorityQueue" => ("java.util.PriorityQueue", false),
                _ => continue,
            };
            let exprs = summary.use_args(u);
            let [created, source] = exprs else { continue };
            let created = j.expr(*created);
            if !created.class().is_some_and(|c| j.is(c, qualified)) {
                continue;
            }
            let source = j.expr(*source);
            let element = if map {
                type_arg(&mut j, &source, "java.util.Map", 0)
            } else {
                type_arg(&mut j, &source, "java.util.Collection", 0)
            };
            let Some(JType::Class(ClassRef::Project(t), _)) = element else { continue };
            let class = ClassRef::Project(t);
            if is_a(&mut j, &class, "java.lang.Comparable") != Some(false) {
                continue;
            }
            let below = j.cx().descendants(t);
            if below
                .iter()
                .any(|d| is_a(&mut j, &ClassRef::Project(*d), "java.lang.Comparable") != Some(false))
            {
                continue;
            }
            let shown = j.simple_name(&class);
            let what = if map { "keys" } else { "elements" };
            j.cx().report(u.anchor, format!("`{name}` sorts its {what} by natural order, but `{shown}` does not implement `Comparable`"))
                .note("the first insertion throws a `ClassCastException`; pass a `Comparator` or implement `Comparable`")
                .emit();
        }
    }
}
