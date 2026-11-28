use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{ARG_LIST, CLASS_DECL, CLASS_TYPE, DECLARATOR, TYPE_ARGS};
use tx0_syntax::SyntaxNode;

use super::support::news_of;

/// `TreeSet`, `TreeMap` and `PriorityQueue` order their elements either by a comparator or
/// by `compareTo`. Without a comparator, the first element added that does not implement
/// `Comparable` throws `ClassCastException`.
///
/// Reported is such a collection created without arguments whose element or key type,
/// written in the instance creation or in the declaration of the variable it initializes,
/// is a class declared in this file that names no supertype at all.
pub(crate) struct UnorderedSortedCollection(RuleInfo);

impl UnorderedSortedCollection {
    pub(crate) fn new() -> Self {
        Self(info(
            "unordered-sorted-collection",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a sorted set, sorted map or priority queue is created without a comparator for elements of a class of this file that is not Comparable, so adding one throws",
        ))
    }
}

impl Default for UnorderedSortedCollection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnorderedSortedCollection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in news_of(
            cx,
            &["TreeSet", "TreeMap", "PriorityQueue", "ConcurrentSkipListSet", "ConcurrentSkipListMap"],
        ) {
            if expr.child(ARG_LIST).is_some_and(|a| a.first_child().is_some())
                || expr.child(tx0_java::kind::CLASS_BODY).is_some()
            {
                continue;
            }
            let Some(created) = expr.child(CLASS_TYPE) else { continue };
            let element = first_type_arg(created).or_else(|| {
                let declarator = expr.parent().filter(|p| p.kind() == DECLARATOR)?;
                let holder = declarator.parent()?;
                crate::scope::type_child(holder).filter(|t| t.kind() == CLASS_TYPE).and_then(first_type_arg)
            });
            let Some(element) = element else { continue };
            let Some(name) = crate::decl::simple_name(element) else { continue };
            if element.child_tokens().filter(|t| tx0_java::kind::NAME_TOKENS.contains(t.kind())).count() != 1
            {
                continue;
            }
            let Some(class) = super::local_types::declared(cx, name) else { continue };
            if class.kind() == CLASS_DECL && super::local_types::stands_alone(class) {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(
                expr,
                "the elements of this sorted collection are not Comparable and no comparator is given",
            )
            .emit();
        }
    }
}

/// The first type argument of a class type, if it is a class type.
fn first_type_arg(ty: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    ty.children().filter(|c| c.kind() == TYPE_ARGS).last()?.first_child().filter(|a| a.kind() == CLASS_TYPE)
}
