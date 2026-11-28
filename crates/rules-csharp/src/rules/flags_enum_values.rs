use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{ENUM_BODY, ENUM_DECL, ENUM_MEMBER, LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_attribute, name_text};

/// Members of a flags enum are combined with `|` and tested with `&`; a member such as `= 3`
/// that is not one bit and not written as a combination of other members overlaps them by
/// accident, so testing for one flag also matches another. Members written as expressions,
/// and zero, are left alone.
pub(crate) struct FlagsEnumValues(RuleInfo);

impl FlagsEnumValues {
    pub(crate) fn new() -> Self {
        Self(info(
            "flags-enum-values",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a `[Flags]` enum has a member whose value is neither a single bit nor a combination of others",
        ))
    }
}

impl Default for FlagsEnumValues {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FlagsEnumValues {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(ENUM_DECL) {
            if !has_attribute(decl, "Flags") {
                continue;
            }
            let Some(body) = decl.child(ENUM_BODY) else { continue };
            let mut values: Vec<u64> = Vec::new();
            let members: Vec<(SyntaxNode<'_>, Option<u64>)> = body
                .children()
                .filter(|m| m.kind() == ENUM_MEMBER)
                .map(|m| (m, m.children().filter(|c| c.kind() == LITERAL).last().and_then(literal_value)))
                .collect();
            for (_, value) in &members {
                if let Some(v) = value {
                    values.push(*v);
                }
            }
            for (member, value) in members {
                let Some(v) = value else { continue };
                if v == 0 || v.is_power_of_two() {
                    continue;
                }
                let bits_covered =
                    values.iter().filter(|o| o.is_power_of_two() && *o & v != 0).fold(0, |a, o| a | o);
                if bits_covered != v {
                    let name = name_text(member);
                    cx.report(
                        member,
                        format!("`{name}` is {v}, neither a single bit nor a combination of other members"),
                    )
                    .emit();
                }
            }
        }
    }
}

fn literal_value(literal: SyntaxNode<'_>) -> Option<u64> {
    let text = String::from_utf8_lossy(literal.text()).replace('_', "").to_ascii_lowercase();
    let text = text.trim_end_matches(['u', 'l']);
    if let Some(hex) = text.strip_prefix("0x") {
        return u64::from_str_radix(hex, 16).ok();
    }
    if let Some(bin) = text.strip_prefix("0b") {
        return u64::from_str_radix(bin, 2).ok();
    }
    text.parse().ok()
}
