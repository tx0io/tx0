use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{ENUM_DECL, ENUM_MEMBER};

use super::info;

/// Members without a value take the previous value plus one. Mixed with explicit values,
/// the implicit ones are easy to misjudge and change silently when a member is inserted,
/// which breaks values stored or sent elsewhere.
///
/// Reported are enums in which some but not all members have an initializer, unless only
/// the first member has one.
pub(crate) struct EnumMixesExplicitAndImplicit(RuleInfo);

impl EnumMixesExplicitAndImplicit {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-mixes-explicit-and-implicit",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "some members of an enum have explicit values and others do not",
        ))
    }
}

impl Default for EnumMixesExplicitAndImplicit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumMixesExplicitAndImplicit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(ENUM_DECL) {
            let members: Vec<_> = decl.children().filter(|m| m.kind() == ENUM_MEMBER).collect();
            let initialized: Vec<bool> = members
                .iter()
                .map(|m| m.children().count() > 0 && m.child_tokens().any(|t| t.kind() == tx0_ts::kind::EQ))
                .collect();
            let count = initialized.iter().filter(|i| **i).count();
            let only_first = count == 1 && initialized.first() == Some(&true);
            if count > 0 && count < members.len() && !only_first {
                let name = decl.child(tx0_ts::kind::NAME).unwrap_or(decl);
                cx.report(name, "some members of this enum have explicit values and others do not").emit();
            }
        }
    }
}
