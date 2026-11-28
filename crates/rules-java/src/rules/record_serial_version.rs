use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::{DECLARATOR, FIELD_DECL, NAME, RECORD_DECL};

use crate::decl;

/// Serialization does not compare the `serialVersionUID` of records, and a record without
/// one has the value 0. Declaring it as `0L` changes nothing.
pub(crate) struct RecordSerialVersion(RuleInfo);

impl RecordSerialVersion {
    pub(crate) fn new() -> Self {
        Self(info(
            "record-serial-version",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a record declares `serialVersionUID` as 0, the value records have anyway",
        ))
    }
}

impl Default for RecordSerialVersion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecordSerialVersion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for record in cx.nodes_of(RECORD_DECL) {
            for field in decl::members(record).filter(|m| m.kind() == FIELD_DECL) {
                for declarator in field.children().filter(|d| d.kind() == DECLARATOR) {
                    if declarator.child(NAME).is_none_or(|n| n.text() != b"serialVersionUID") {
                        continue;
                    }
                    let zero = super::support::initializer(declarator)
                        .and_then(super::facts::int_value)
                        .is_some_and(|v| v == 0);
                    if zero {
                        found.push(declarator);
                    }
                }
            }
        }
        for declarator in found {
            cx.report(declarator, "records have this serialVersionUID without declaring it").emit();
        }
    }
}
