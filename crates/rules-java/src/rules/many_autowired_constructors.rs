use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, CONSTRUCTOR_DECL};

use super::facts::{annotation_value, annotations_named};
use crate::decl;

/// Spring creates a bean through the one constructor marked `@Autowired`; with several
/// of them required, it cannot choose and fails when the context starts, as the
/// documentation of `@Autowired` says.
///
/// Reported is the second and later constructor marked `@Autowired` without
/// `required = false` in one class.
pub(crate) struct ManyAutowiredConstructors(RuleInfo);

impl ManyAutowiredConstructors {
    pub(crate) fn new() -> Self {
        Self(info(
            "ambiguous-injection-constructors",
            Tier::Default,
            Level::Error,
            &["bug"],
            "more than one constructor of a class is marked @Autowired, which Spring rejects",
        ))
    }
}

impl Default for ManyAutowiredConstructors {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyAutowiredConstructors {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "org.springframework") {
            return;
        }
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let marked: Vec<_> = decl::members(class)
                .filter(|m| m.kind() == CONSTRUCTOR_DECL)
                .filter_map(|m| annotations_named(m, &["Autowired"]).into_iter().next())
                .filter(|a| annotation_value(*a, "required").is_none_or(|v| v.text() != b"false"))
                .collect();
            for annotation in marked.iter().skip(1) {
                found.push((*annotation, "another constructor of this class is already `@Autowired`"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
