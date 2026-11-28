use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_CALL, METHOD_DECL, THROW_STMT};

use crate::decl;

/// The contract of `Iterator.next()` is to throw `NoSuchElementException` when there are
/// no more elements, and callers such as `for` loops over a `Spliterator` and Guava's
/// helpers rely on that exception. A `next()` that just returns `items[index++]` throws an
/// `ArrayIndexOutOfBoundsException` instead, or returns garbage.
///
/// Reported is `next()` without parameters in a class that implements `Iterator` or
/// `ListIterator`, whose body contains no `throw` and calls no method that could check for
/// the end.
pub(crate) struct IteratorNextWithoutEnd(RuleInfo);

impl IteratorNextWithoutEnd {
    pub(crate) fn new() -> Self {
        Self(info(
            "iterator-next-without-end",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "next() of an iterator neither checks for the end nor delegates, so it fails with the wrong exception",
        ))
    }
}

impl Default for IteratorNextWithoutEnd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IteratorNextWithoutEnd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_supertype(class, "Iterator") && !decl::has_supertype(class, "ListIterator") {
                continue;
            }
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                if !decl::is_method(method, "next", 0) {
                    continue;
                }
                let Some(body) = decl::body(method) else { continue };
                if body.descendants().any(|n| n.kind() == THROW_STMT || n.kind() == METHOD_CALL) {
                    continue;
                }
                let name = method.child(tx0_java::kind::NAME).unwrap_or(method);
                found.push((name, "this `next()` never throws `NoSuchElementException` at the end"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
