use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ENUM_DECL, ENUM_MEMBER, EQ};

use super::info;
use crate::syntax::{Constant, constant, recovered};

/// Two problems with the values of an enum's members:
///
/// - `enum Status { Open = 1, Closed = 1 }`: two members with the same literal value cannot
///   be told apart at run time; `Status.Closed === Status.Open` holds, and a reverse lookup
///   of a numeric enum finds only the last name. Usually a value was copied and not changed.
/// - `enum Mode { Off = 0, On = "on" }`: an enum that mixes numbers and strings loses the
///   reverse mapping for some members and makes checks such as `typeof value === "number"`
///   unreliable.
///
/// Only members with a literal value are compared. Aliases, as `Default = 0, None = 0`, are
/// sometimes meant, which is why the rule is recommended rather than on by default.
pub(crate) struct EnumValueClash(RuleInfo);

impl EnumValueClash {
    pub(crate) fn new() -> Self {
        Self(info(
            "enum-value-clash",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "two members of an enum have the same value, or the enum mixes numbers and strings",
        ))
    }
}

impl Default for EnumValueClash {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EnumValueClash {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ENUM_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for decl in cx.nodes_of(ENUM_DECL) {
            if recovered(decl) {
                continue;
            }
            let mut seen: Vec<Constant> = Vec::new();
            let (mut numbers, mut strings) = (false, false);
            for member in decl.children().filter(|m| m.kind() == ENUM_MEMBER) {
                let value = member.child_token(EQ).and_then(|_| member.children().last()).and_then(constant);
                let value = match value {
                    Some(value @ Constant::Number(_)) => {
                        numbers = true;
                        value
                    }
                    Some(value @ Constant::String(_)) => {
                        strings = true;
                        value
                    }
                    _ => continue,
                };
                if seen.contains(&value) {
                    let name = member.first_token().map_or("", crate::syntax::token_str).to_owned();
                    cx.report(member, format!("`{name}` has the same value as an earlier member")).emit();
                } else {
                    seen.push(value);
                }
            }
            if numbers && strings {
                let name =
                    decl.child(tx0_ts::kind::NAME).map(|n| String::from_utf8_lossy(n.text()).into_owned());
                let anchor = decl.child(tx0_ts::kind::NAME).unwrap_or(decl);
                cx.report(
                    anchor,
                    format!("the enum `{}` mixes number and string values", name.unwrap_or_default()),
                )
                .emit();
            }
        }
    }
}
