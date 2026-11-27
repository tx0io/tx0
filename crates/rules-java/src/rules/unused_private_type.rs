use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{CLASS_DECL, ENUM_DECL, INTERFACE_DECL, NAME, PRIVATE_KW, RECORD_DECL};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::{Occurrences, annotated, has_modifier, name_of};

/// A private nested class, interface, enum or record that nothing in its file mentions can
/// never be used, since nothing outside the file can see it.
///
/// A type counts as used when its name occurs anywhere else in the file, as an identifier
/// or as the whole of a string literal. Types with annotations are left alone.
pub(crate) struct UnusedPrivateType(RuleInfo);

impl UnusedPrivateType {
    pub(crate) fn new() -> Self {
        Self(info(
            "dead-private-type",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "nothing in its file refers to a private nested type",
        ))
    }
}

impl Default for UnusedPrivateType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnusedPrivateType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut types: Vec<_> = [CLASS_DECL, INTERFACE_DECL, ENUM_DECL, RECORD_DECL]
            .into_iter()
            .flat_map(|k| cx.nodes_of(k))
            .filter(|t| has_modifier(*t, PRIVATE_KW) && !annotated(*t, &[]))
            .collect();
        if types.is_empty() {
            return;
        }
        types.sort_by_key(|t| t.id());
        let occurrences = Occurrences::of(cx);
        let text = cx.tree().text();
        let mut found = Vec::new();
        for ty in types {
            let Some(name) = name_of(ty) else { continue };
            if occurrences.count(text, name.as_bytes()) == 1 && !occurrences.in_string(text, name) {
                found.push((ty.child(NAME).unwrap_or(ty), name.to_owned()));
            }
        }
        for (node, name) in found {
            cx.report(node, format!("the private type `{name}` is never used")).emit();
        }
    }
}
