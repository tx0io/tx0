use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{LITERAL_TYPE, TYPE_ALIAS_DECL, UNION_TYPE};

use super::{info, shape};

/// A long union written inline is hard to read and is usually repeated wherever the same
/// set of values is needed. A named type alias or an enum gives it one place and a name.
///
/// Reported are union types with more members than the parameter `max` (5 by default),
/// except unions of string or number literals declared directly as a type alias, which
/// name them already.
pub(crate) struct WideUnionType(RuleInfo);

impl WideUnionType {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "wide-union-type",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a union type lists more members than the configured maximum",
        );
        info.params = vec![super::shape::integer_param("max", 5, "the most members a union type may have")];
        Self(info)
    }
}

impl Default for WideUnionType {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WideUnionType {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('|') {
            return;
        }
        let max = shape::limit(cx, "max");
        for union in cx.nodes_of(UNION_TYPE) {
            if union.parent().is_some_and(|p| p.kind() == UNION_TYPE) {
                continue;
            }
            let count = union.children().count();
            let named_literals = union.parent().is_some_and(|p| p.kind() == TYPE_ALIAS_DECL)
                && union.children().all(|m| m.kind() == LITERAL_TYPE);
            if count > max && !named_literals {
                cx.report(union, format!("this union has {count} members, more than {max}")).emit();
            }
        }
    }
}
