use tx0_c::kind::{FIELD_DECL, FIELD_DECLARATOR, FIELD_LIST, NAME, STRUCT_SPEC};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info_with;

/// A struct with many fields usually holds several things that could be structs of their
/// own, and every function that takes it sees all of them. Fields are counted per
/// declarator, so `int x, y;` counts two; fields of nested structs count for the nested
/// struct only. The maximum is the parameter `max`, 40 by default.
pub(crate) struct StructFieldCount(RuleInfo);

impl StructFieldCount {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "struct-field-count",
            Tier::Strict,
            &["maintainability"],
            "a struct has more fields than the configured maximum",
            &[("max", 40, "the most fields a struct may have")],
        ))
    }
}

impl Default for StructFieldCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StructFieldCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[STRUCT_SPEC])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for spec in cx.nodes_of(STRUCT_SPEC) {
            let Some(list) = spec.child(FIELD_LIST) else { continue };
            let count: usize = list
                .children()
                .filter(|c| c.kind() == FIELD_DECL)
                .map(|d| d.children().filter(|c| c.kind() == FIELD_DECLARATOR).count().max(1))
                .sum();
            if i64::try_from(count).unwrap_or(i64::MAX) <= max {
                continue;
            }
            let name = spec.child(NAME).map(|n| format!("`{}`", String::from_utf8_lossy(n.text())));
            let subject = name.unwrap_or_else(|| "this struct".to_owned());
            let at = spec.child(NAME).unwrap_or(list);
            cx.report(at, format!("{subject} has {count} fields, more than {max}"))
                .note("group related fields into structs of their own")
                .emit();
        }
    }
}
