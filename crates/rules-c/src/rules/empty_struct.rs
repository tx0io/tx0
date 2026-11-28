use tx0_c::kind::{FIELD_LIST, STRUCT_SPEC, UNION_SPEC};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `struct marker {};` is a GNU extension; standard C requires at least one member, and
/// the size of such a struct is 0 in GNU C but 1 in C++.
pub(crate) struct EmptyStruct(RuleInfo);

impl EmptyStruct {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-struct",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a struct or union is defined without members, an extension of GNU C",
        ))
    }
}

impl Default for EmptyStruct {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyStruct {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(FIELD_LIST)
            .filter(|f| {
                f.children().next().is_none()
                    && f.parent().is_some_and(|p| p.kind() == STRUCT_SPEC || p.kind() == UNION_SPEC)
            })
            .collect();
        for list in found {
            let Some(spec) = list.parent() else { continue };
            cx.report(spec, "a struct without members is an extension of GNU C").emit();
        }
    }
}
