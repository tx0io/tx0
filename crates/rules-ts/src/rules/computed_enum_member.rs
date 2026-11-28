use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ENUM_DECL, ENUM_MEMBER, NAME_REF};

use super::info;
use crate::syntax::{constant, unparen};

/// An enum whose members are literals can be inlined, compared exhaustively and
/// understood without running code. A member initialized with a call or another
/// expression is evaluated at run time, prevents `const enum`, and its value is not
/// visible where the enum is declared.
///
/// Reported are enum members initialized with something other than a number or string
/// literal, a negated number, or a reference to another member of the same enum.
pub(crate) struct ComputedEnumMember(RuleInfo);

impl ComputedEnumMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "computed-enum-member",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an enum member is initialized with a computed value instead of a literal",
        ))
    }
}

impl Default for ComputedEnumMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComputedEnumMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(ENUM_DECL) {
            let names: Vec<&[u8]> = decl
                .children()
                .filter(|m| m.kind() == ENUM_MEMBER)
                .filter_map(|m| m.first_token().map(tx0_syntax::SyntaxToken::text))
                .collect();
            for member in decl.children().filter(|m| m.kind() == ENUM_MEMBER) {
                let Some(value) = member.children().last().map(unparen) else { continue };
                if member.children().count() == 0 || constant(value).is_some() {
                    continue;
                }
                let member_ref = value.kind() == NAME_REF && names.contains(&value.text());
                let bits = value.descendants().chain(std::iter::once(value)).all(|n| {
                    n.kind() != tx0_ts::kind::CALL_EXPR
                        && n.kind() != tx0_ts::kind::NEW_EXPR
                        && n.kind() != tx0_ts::kind::MEMBER_EXPR
                }) && value
                    .descendants()
                    .filter(|n| n.kind() == NAME_REF)
                    .all(|n| names.contains(&n.text()));
                if !member_ref && !bits {
                    cx.report(value, "this enum member is computed when the code runs").emit();
                }
            }
        }
    }
}
