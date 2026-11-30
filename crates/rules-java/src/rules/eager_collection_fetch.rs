use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::ANNOTATION;
use tx0_rule::{Context, Rule, Triggers};

use super::facts::{annotation_simple_name, annotation_value};
use super::info;

/// A collection mapping with `fetch = FetchType.EAGER` makes JPA load the whole collection
/// whenever the owning entity is loaded, whether the code uses it or not: one more query
/// or a wide join for every entity of every result, and with several eager collections a
/// cartesian product of their rows. Lazy loading, with a fetch join or an entity graph
/// where a query needs the collection, loads it only then.
///
/// Reported is `fetch = FetchType.EAGER` on `@OneToMany`, `@ManyToMany` or
/// `@ElementCollection`, in a file that imports the persistence annotations. Single-valued
/// associations, which are eager by default, are left alone.
pub(crate) struct EagerCollectionFetch(RuleInfo);

impl EagerCollectionFetch {
    pub(crate) fn new() -> Self {
        Self(info(
            "eager-collection-fetch",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a JPA collection mapping is fetched eagerly, so every load of the entity also loads the whole collection",
        ))
    }
}

impl Default for EagerCollectionFetch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EagerCollectionFetch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ANNOTATION]).tokens(&["EAGER"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !super::support::imports_from(cx, "jakarta.persistence")
            && !super::support::imports_from(cx, "javax.persistence")
        {
            return;
        }
        let mut found = Vec::new();
        for annotation in cx.nodes_of(ANNOTATION) {
            let Some(name) = annotation_simple_name(annotation) else { continue };
            if ![&b"OneToMany"[..], b"ManyToMany", b"ElementCollection"].contains(&name) {
                continue;
            }
            if let Some(fetch) = annotation_value(annotation, "fetch")
                && fetch.last_token().is_some_and(|t| t.text() == b"EAGER")
            {
                found.push((fetch, String::from_utf8_lossy(name).into_owned()));
            }
        }
        for (fetch, name) in found {
            cx.report(fetch, format!("this `@{name}` collection is loaded with every load of its entity"))
                .note("fetch it lazily and load it with a fetch join or an entity graph where it is needed")
                .emit();
        }
    }
}
