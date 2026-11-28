use tx0_c::kind::{ARRAY_DECLARATOR, FIELD_DECL, FIELD_DECLARATOR, FIELD_LIST, LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `struct msg { int len; char text[1]; };` allocated with room for more and indexed past
/// the first element: an access beyond the declared length is undefined, and compilers
/// that check bounds or optimize on them break it. A flexible array member, `char text[];`,
/// says the same in standard C.
pub(crate) struct OneElementTrailingArray(RuleInfo);

impl OneElementTrailingArray {
    pub(crate) fn new() -> Self {
        Self(info(
            "one-element-trailing-array",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a struct ends with an array of one element, used as an old form of flexible array",
        ))
    }
}

impl Default for OneElementTrailingArray {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OneElementTrailingArray {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(FIELD_LIST)
            .filter(|list| list.children().filter(|c| c.kind() == FIELD_DECL).nth(1).is_some())
            .filter_map(|list| list.children().filter(|c| c.kind() == FIELD_DECL).last())
            .collect();
        for decl in found {
            let Some(field) = decl.children().filter(|c| c.kind() == FIELD_DECLARATOR).last() else {
                continue;
            };
            let Some(array) = field.first_child().filter(|d| d.kind() == ARRAY_DECLARATOR) else { continue };
            let one = array.children().any(|c| c.kind() == LITERAL && crate::facts::constant(c) == Some(1));
            if !one || array.children().any(|c| c.kind() == ARRAY_DECLARATOR) {
                continue;
            }
            cx.report(
                array,
                "this one-element array at the end of the struct may be used as a flexible array",
            )
            .emit();
        }
    }
}
