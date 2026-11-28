use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FIELD_DECL, NAME, STATIC_KW};

/// A `MessageDigest` accumulates input between `update` and `digest`. Kept in a field of an
/// object used from several threads, two hashes in progress corrupt each other. A new
/// digest per call, or one per thread, keeps them apart.
///
/// Reported is an instance field declared as `MessageDigest`.
pub(crate) struct DigestInField(RuleInfo);

impl DigestInField {
    pub(crate) fn new() -> Self {
        Self(info(
            "digest-in-field",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a `MessageDigest` is kept in an instance field, so concurrent calls on the same object mix their input",
        ))
    }
}

impl Default for DigestInField {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DigestInField {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for field in cx.nodes_of(FIELD_DECL) {
            if crate::decl::has_modifier(field, STATIC_KW) {
                continue;
            }
            if crate::scope::type_child(field).and_then(crate::decl::simple_name) == Some(b"MessageDigest") {
                found.extend(
                    field.children().filter(|d| d.kind() == DECLARATOR).filter_map(|d| d.child(NAME)),
                );
            }
        }
        for name in found {
            cx.report(name, "concurrent uses of this digest mix their input").emit();
        }
    }
}
