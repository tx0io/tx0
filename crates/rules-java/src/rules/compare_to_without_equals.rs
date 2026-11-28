use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, METHOD_DECL, NAME};

use crate::decl;

/// A `TreeSet` treats two elements as the same when `compareTo` returns 0, a `HashSet` when
/// `equals` returns true. With `compareTo` defined and `equals` inherited from `Object`,
/// the two disagree, and `Comparable` asks for them to agree.
///
/// Reported is `compareTo` with one parameter in a class that implements `Comparable`
/// directly and declares no `equals`.
pub(crate) struct CompareToWithoutEquals(RuleInfo);

impl CompareToWithoutEquals {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-to-without-equals",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a class defines `compareTo` but keeps the `equals` of `Object`, so sorted and hashed collections disagree about which elements are the same",
        ))
    }
}

impl Default for CompareToWithoutEquals {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareToWithoutEquals {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::has_supertype(class, "Comparable")
                || class.child(tx0_java::kind::EXTENDS_CLAUSE).is_some()
            {
                continue;
            }
            let methods: Vec<_> = decl::members(class).filter(|m| m.kind() == METHOD_DECL).collect();
            let Some(compare) = methods.iter().find(|m| decl::is_method(**m, "compareTo", 1)) else {
                continue;
            };
            if !methods.iter().any(|m| decl::is_method(*m, "equals", 1)) {
                found.push(*compare);
            }
        }
        for method in found {
            cx.report(method.child(NAME).unwrap_or(method), "compareTo is defined but equals is not").emit();
        }
    }
}
