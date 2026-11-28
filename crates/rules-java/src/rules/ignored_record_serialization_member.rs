use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FIELD_DECL, METHOD_DECL, NAME, RECORD_DECL};

use crate::decl;

/// Records are serialized through their components and canonical constructor only.
/// `writeObject`, `readObject`, `readObjectNoData`, `writeExternal`, `readExternal` and
/// `serialPersistentFields` in a record are never used, so whatever they were meant to do
/// does not happen.
pub(crate) struct IgnoredRecordSerializationMember(RuleInfo);

impl IgnoredRecordSerializationMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "record-serialization-hook-unused",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a record declares a serialization method or field that serialization ignores for records",
        ))
    }
}

impl Default for IgnoredRecordSerializationMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IgnoredRecordSerializationMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for record in cx.nodes_of(RECORD_DECL) {
            for member in decl::members(record) {
                if member.kind() == METHOD_DECL {
                    let name = decl::name(member).unwrap_or_default();
                    let params = decl::parameters(member).len();
                    let ignored = matches!(
                        (name, params),
                        (b"writeObject" | b"readObject", 1) | (b"readObjectNoData", 0)
                    );
                    if ignored && !decl::has_modifier(member, tx0_java::kind::STATIC_KW) {
                        found.push(member.child(NAME).unwrap_or(member));
                    }
                } else if member.kind() == FIELD_DECL {
                    for declarator in member.children().filter(|d| d.kind() == DECLARATOR) {
                        if let Some(name) =
                            declarator.child(NAME).filter(|n| n.text() == b"serialPersistentFields")
                        {
                            found.push(name);
                        }
                    }
                }
            }
        }
        for node in found {
            cx.report(node, "serialization ignores this member in a record").emit();
        }
    }
}
