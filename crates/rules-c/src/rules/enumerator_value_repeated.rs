use tx0_c::kind::{ENUMERATOR, ENUMERATOR_LIST, EQ};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `enum { A = 1, B, C = 2 };`: `B` counts on to 2, which `C` also has, so code that
/// tells the two apart by value cannot. Usually a value was meant to leave a gap.
///
/// The values must be written with literals; enumerators given the same value on purpose,
/// both with an explicit value, are left alone.
pub(crate) struct EnumeratorValueRepeated(RuleInfo);

impl EnumeratorValueRepeated {
    pub(crate) fn new() -> Self {
        Self(info(
            "enumerator-value-repeated",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an enumerator without a value of its own gets the same value as another enumerator of the enum",
        ))
    }
}

impl Default for EnumeratorValueRepeated {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumeratorValueRepeated {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found_lists: Vec<_> = cx.nodes_of(ENUMERATOR_LIST).collect();
        for list in found_lists {
            if crate::syntax::has_directive(list) {
                continue;
            }
            let mut values: Vec<(i128, bool, tx0_syntax::SyntaxNode<'_>)> = Vec::new();
            let mut next = 0i128;
            let mut known = true;
            for enumerator in list.children().filter(|c| c.kind() == ENUMERATOR) {
                let explicit = enumerator.child_token(EQ).is_some();
                let value = if explicit {
                    if let Some(v) = enumerator.children().last().and_then(crate::facts::constant) {
                        v
                    } else {
                        known = false;
                        break;
                    }
                } else {
                    next
                };
                values.push((value, explicit, enumerator));
                next = value + 1;
            }
            if !known {
                continue;
            }
            for (i, (value, explicit, enumerator)) in values.iter().enumerate() {
                let earlier = values[..i].iter().find(|(v, e, _)| v == value && !(*e && *explicit));
                if let Some((_, _, other)) = earlier {
                    let name = enumerator.first_token().map(crate::facts::name_of).unwrap_or_default();
                    let other_name = other.first_token().map(crate::facts::name_of).unwrap_or_default();
                    cx.report(*enumerator, format!("`{name}` has the value {value}, as `{other_name}` does"))
                        .label(*other, "the same value")
                        .emit();
                }
            }
        }
    }
}
