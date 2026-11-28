use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_rust::kind::{PATH_TYPE, RECORD_FIELD, RECORD_FIELD_LIST, STRUCT};

use super::info;
use crate::syntax::{item_name, path_text};

/// A struct with many `bool` fields is often a state machine or a set of options in
/// disguise: the fields allow combinations that make no sense, and every function has to
/// check them. An enum, or a set of flags, describes the states that exist. The maximum is
/// the parameter `max_bools`, 3 by default.
pub(crate) struct ManyBoolFields(RuleInfo);

impl ManyBoolFields {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "many-bool-fields",
            Tier::Strict,
            Level::Note,
            &["smell"],
            "a struct has more `bool` fields than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_bools".to_owned(),
            default: ParamValue::Integer(3),
            description: "the most `bool` fields a struct may have".to_owned(),
        }];
        Self(info)
    }
}

impl Default for ManyBoolFields {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManyBoolFields {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_bools")).unwrap_or(usize::MAX);
        for item in cx.nodes_of(STRUCT) {
            let Some(fields) = item.child(RECORD_FIELD_LIST) else { continue };
            let count = fields
                .children()
                .filter(|f| f.kind() == RECORD_FIELD)
                .filter(|f| f.children().any(|t| t.kind() == PATH_TYPE && path_text(t) == "bool"))
                .count();
            if count > max {
                let name = item_name(item).unwrap_or("this struct").to_owned();
                cx.report(
                    item.child(tx0_rust::kind::NAME).unwrap_or(item),
                    format!("`{name}` has {count} `bool` fields, more than {max}"),
                )
                .note("an enum or a set of flags describes the valid states")
                .emit();
            }
        }
    }
}
