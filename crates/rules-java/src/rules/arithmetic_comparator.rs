use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, METHOD_REF, NAME_TOKENS, NEW_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, recovered};
use crate::types::names_class;

/// `numbers.stream().max(Integer::max)` compiles, since `Integer.max` takes two `int`s and
/// returns an `int` like a `Comparator`, but it is not a comparison: its result is a
/// number, whose sign says nothing about the order of the two values. `Comparator` asks
/// for a negative, zero or positive result by order. The intended comparator is
/// `Integer::compare` or `Comparator.naturalOrder()`.
///
/// Reported is a reference to `max`, `min` or `sum` of `Math` or a numeric box, passed to
/// `sort`, `sorted`, `max`, `min`, `maxBy`, `minBy`, `comparing`, `thenComparing` or to
/// the constructor of a `TreeMap`, `TreeSet` or `PriorityQueue`.
pub(crate) struct ArithmeticComparator(RuleInfo);

impl ArithmeticComparator {
    pub(crate) fn new() -> Self {
        Self(info(
            "arithmetic-comparator",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a reference to max, min or sum is passed where a comparator is expected",
        ))
    }
}

impl Default for ArithmeticComparator {
    fn default() -> Self {
        Self::new()
    }
}

const CLASSES: [&str; 7] = [
    "java.lang.Math",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Double",
    "java.lang.Float",
];

const TAKERS: [&str; 8] = ["sort", "sorted", "max", "min", "maxBy", "minBy", "comparing", "thenComparing"];
const ORDERED: [&[u8]; 4] = [b"TreeMap", b"TreeSet", b"PriorityQueue", b"PriorityBlockingQueue"];

impl Rule for ArithmeticComparator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_REF])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for reference in cx.nodes_of(METHOD_REF) {
            let Some(method) = reference.last_token().filter(|t| NAME_TOKENS.contains(t.kind())) else {
                continue;
            };
            if !matches!(method.text(), b"max" | b"min" | b"sum") {
                continue;
            }
            let Some(class) = reference.first_child() else { continue };
            if !CLASSES.iter().any(|c| names_class(&scopes, class, c)) {
                continue;
            }
            let Some(args) = reference.parent().filter(|p| p.kind() == ARG_LIST) else { continue };
            let Some(owner) = args.parent() else { continue };
            let takes = if owner.kind() == NEW_EXPR {
                owner
                    .child(tx0_java::kind::CLASS_TYPE)
                    .and_then(crate::decl::simple_name)
                    .is_some_and(|n| ORDERED.contains(&n))
            } else {
                Call::of(owner).is_some_and(|c| TAKERS.iter().any(|t| c.named(t)))
            };
            if takes && !recovered(reference) {
                found.push(reference);
            }
        }
        for reference in found {
            let text = one_line(cx, reference);
            cx.report(reference, format!("`{text}` returns a number, not an order, so it does not compare"))
                .note("a comparator returns a negative, zero or positive number by the order of its arguments; `Integer::compare` is one")
                .emit();
        }
    }
}
