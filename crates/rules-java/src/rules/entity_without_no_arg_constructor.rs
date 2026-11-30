use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ABSTRACT_KW, CLASS_DECL, CONSTRUCTOR_DECL};
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_means, annotations_named};
use super::info;
use crate::decl;

/// JPA creates entities and embeddable classes through a constructor without parameters,
/// as the Jakarta Persistence specification requires, and then fills their fields. A class
/// that declares only constructors with parameters has none, so the provider fails when it
/// loads such an object from the database, often only when the first query runs.
///
/// Reported is a non-abstract class annotated `@Entity` or `@Embeddable` that declares
/// constructors, or has Lombok generate one with `@AllArgsConstructor` or `@Builder`, but
/// has none without parameters, in a file that imports the persistence annotations. Classes with Lombok's `@NoArgsConstructor` or a custom instantiator are left
/// alone.
pub(crate) struct EntityWithoutNoArgConstructor(RuleInfo);

impl EntityWithoutNoArgConstructor {
    pub(crate) fn new() -> Self {
        Self(info(
            "entity-without-no-arg-constructor",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a JPA entity or embeddable class has no constructor without parameters, which the persistence provider needs",
        ))
    }
}

impl Default for EntityWithoutNoArgConstructor {
    fn default() -> Self {
        Self::new()
    }
}

/// Annotations that generate constructors or replace the provider's way of creating objects.
const MAKERS: [&str; 3] = ["NoArgsConstructor", "EmbeddableInstantiator", "Instantiator"];

/// The class annotations of the two persistence packages that need the constructor.
const PERSISTENT: [&str; 4] = [
    "jakarta.persistence.Entity",
    "javax.persistence.Entity",
    "jakarta.persistence.Embeddable",
    "javax.persistence.Embeddable",
];

impl Rule for EntityWithoutNoArgConstructor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CLASS_DECL]).tokens(&["Entity", "Embeddable"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "jakarta.persistence")
            && !super::support::imports_from(cx, "javax.persistence")
        {
            return;
        }
        let scopes = crate::scope::Scopes::of(cx);
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            let Some(annotation) = annotations_named(class, &["Entity", "Embeddable"])
                .into_iter()
                .find(|a| annotation_means(&scopes, *a, &PERSISTENT))
            else {
                continue;
            };
            if decl::has_modifier(class, ABSTRACT_KW) || !annotations_named(class, &MAKERS).is_empty() {
                continue;
            }
            let mut constructors = decl::members(class).filter(|m| m.kind() == CONSTRUCTOR_DECL).peekable();
            let generated =
                !annotations_named(class, &["AllArgsConstructor", "Builder", "SuperBuilder"]).is_empty();
            if constructors.peek().is_none() && !generated {
                continue;
            }
            if constructors.any(|c| decl::parameters(c).is_empty()) {
                continue;
            }
            found.push((class.child(tx0_java::kind::NAME).unwrap_or(class), annotation));
        }
        for (name, annotation) in found {
            let kind = super::facts::annotation_simple_name(annotation)
                .map(String::from_utf8_lossy)
                .unwrap_or_default();
            cx.report(
                name,
                format!(
                    "this `@{kind}` class has no constructor without parameters, so JPA cannot create it"
                ),
            )
            .note("add a protected constructor without parameters for the persistence provider")
            .emit();
        }
    }
}
