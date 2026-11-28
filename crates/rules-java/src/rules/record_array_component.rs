use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARRAY_TYPE, METHOD_DECL, NAME, RECORD_COMPONENT, RECORD_DECL, RECORD_HEADER};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::{is_method, members};
use crate::scope::type_child;

/// The `equals` and `hashCode` a record gets compare its components with their own
/// `equals` and `hashCode`, which for an array means identity: two records holding arrays
/// with the same elements are not equal, and land in different buckets of a hash map.
/// Overriding both methods with `Arrays.equals` and `Arrays.hashCode`, or holding a `List`,
/// compares the contents.
///
/// Reported are array components of records that override neither `equals` nor
/// `hashCode`.
pub(crate) struct RecordArrayComponent(RuleInfo);

impl RecordArrayComponent {
    pub(crate) fn new() -> Self {
        Self(info(
            "record-array-component",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a record holds an array, which its generated `equals` and `hashCode` compare by identity",
        ))
    }
}

impl Default for RecordArrayComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RecordArrayComponent {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[RECORD_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for record in cx.nodes_of(RECORD_DECL) {
            let overrides = members(record).any(|m| {
                m.kind() == METHOD_DECL && (is_method(m, "equals", 1) || is_method(m, "hashCode", 0))
            });
            if overrides {
                continue;
            }
            let Some(header) = record.child(RECORD_HEADER) else { continue };
            for component in header.children().filter(|c| c.kind() == RECORD_COMPONENT) {
                let array = type_child(component).is_some_and(|t| t.kind() == ARRAY_TYPE)
                    || component.child_tokens().any(|t| t.kind() == tx0_java::kind::DOT3);
                if !array {
                    continue;
                }
                let Some(name) = component.child(NAME) else { continue };
                let text = cx.text_of(name).to_owned();
                cx.report(name, format!("the array `{text}` is compared by identity in the record's `equals`"))
                    .note("override `equals` and `hashCode` with `Arrays.equals` and `Arrays.hashCode`, or hold a `List`")
                    .emit();
            }
        }
    }
}
