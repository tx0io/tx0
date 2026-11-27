use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{CLASS_DECL, FIELD_DECL, METHOD_DECL, NAME};

use super::facts::annotations_named;
use crate::decl;

/// JPA reads the mapping of an entity either from its fields or from its getters, chosen by
/// where `@Id` sits. Annotations on the other kind of member are silently ignored, so a
/// `@Column` there changes nothing.
///
/// Reported is a getter with a mapping annotation in an entity whose fields also carry
/// one, or the other way around, reported at the first member of the losing kind.
pub(crate) struct MixedPersistenceAccess(RuleInfo);

impl MixedPersistenceAccess {
    pub(crate) fn new() -> Self {
        Self(info(
            "mixed-persistence-access",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a JPA entity puts mapping annotations on both fields and getters, so the provider ignores one of the two sets",
        ))
    }
}

impl Default for MixedPersistenceAccess {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MixedPersistenceAccess {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mapping = [
            "Id",
            "Column",
            "Basic",
            "OneToMany",
            "ManyToOne",
            "OneToOne",
            "ManyToMany",
            "JoinColumn",
            "Embedded",
            "EmbeddedId",
            "Lob",
            "Enumerated",
            "Temporal",
            "Version",
            "GeneratedValue",
        ];
        let mut found = Vec::new();
        for class in cx.nodes_of(CLASS_DECL) {
            if !decl::annotated(class, "Entity")
                && !decl::annotated(class, "MappedSuperclass")
                && !decl::annotated(class, "Embeddable")
            {
                continue;
            }
            let fields: Vec<_> = decl::members(class)
                .filter(|m| m.kind() == FIELD_DECL && !annotations_named(*m, &mapping).is_empty())
                .collect();
            let getters: Vec<_> = decl::members(class)
                .filter(|m| {
                    m.kind() == METHOD_DECL
                        && decl::name(*m).is_some_and(|n| n.starts_with(b"get") || n.starts_with(b"is"))
                        && !annotations_named(*m, &mapping).is_empty()
                })
                .collect();
            if fields.is_empty() || getters.is_empty() {
                continue;
            }
            let id_on_field = fields.iter().any(|f| !annotations_named(*f, &["Id", "EmbeddedId"]).is_empty());
            let losing = if id_on_field { getters[0] } else { fields[0] };
            found.push(losing);
        }
        for member in found {
            let at = member
                .child(NAME)
                .or_else(|| member.children().find(|c| c.kind() == tx0_java::kind::DECLARATOR))
                .unwrap_or(member);
            cx.report(at, "the provider ignores these annotations, since the mapping is read from the other kind of member").emit();
        }
    }
}
