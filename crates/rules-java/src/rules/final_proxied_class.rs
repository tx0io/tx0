use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::{CLASS_DECL, FINAL_KW, METHOD_DECL, PRIVATE_KW, STATIC_KW};

use super::facts::{annotation_value, annotations_named};
use crate::decl;

/// Spring subclasses `@Configuration` classes so that calls between `@Bean` methods return
/// the shared bean, and JPA providers subclass entities to load them lazily. A `final`
/// class cannot be subclassed, so Spring refuses to start, and a `final` method of an
/// entity cannot be intercepted, so it reads fields that were never loaded.
///
/// Reported is a final class annotated `@Configuration`, unless it sets `proxyBeanMethods`
/// to `false`, or `@Entity`, `@Embeddable` or `@MappedSuperclass`, and a final instance
/// method of such an entity class that is not private.
pub(crate) struct FinalProxiedClass(RuleInfo);

impl FinalProxiedClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "final-proxied-class",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a class that the framework subclasses at run time is final, or an entity has final methods",
        ))
    }
}

impl Default for FinalProxiedClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalProxiedClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let configuration = annotations_named(class, &["Configuration"]);
            let proxied = configuration
                .iter()
                .any(|a| annotation_value(*a, "proxyBeanMethods").is_none_or(|v| v.text() != b"false"));
            let entity = !annotations_named(class, &["Entity", "Embeddable", "MappedSuperclass"]).is_empty();
            let name = class.child(tx0_java::kind::NAME).unwrap_or(class);
            if decl::has_modifier(class, FINAL_KW) && (proxied || entity) {
                let what = if entity { "an entity" } else { "a `@Configuration` class" };
                found.push((name, format!("{what} cannot be final, since it is subclassed at run time")));
                continue;
            }
            if !entity {
                continue;
            }
            for method in decl::members(class).filter(|m| m.kind() == METHOD_DECL) {
                if decl::has_modifier(method, FINAL_KW)
                    && !decl::has_modifier(method, PRIVATE_KW)
                    && !decl::has_modifier(method, STATIC_KW)
                {
                    let name = method.child(tx0_java::kind::NAME).unwrap_or(method);
                    found.push((
                        name,
                        "a final method of an entity cannot be intercepted to load lazy fields".to_owned(),
                    ));
                }
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
