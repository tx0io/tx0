use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_ts::kind::{LITERAL_TYPE, UNION_TYPE};

use super::info;

/// `string | any` is `any` and `string | unknown` is `unknown`, so the other members check
/// nothing. `string | "auto"` is `string`; the literal only documents a value that the
/// type does not single out.
///
/// Reported are union types with a member that is `any` or `unknown`, or with a string,
/// number or boolean literal together with its primitive type. Such literals are also
/// written on purpose, so that editors suggest them, which is why the rule is strict.
pub(crate) struct RedundantUnionMember(RuleInfo);

impl RedundantUnionMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-union-member",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a union type includes `any` or `unknown`, or a literal next to its own primitive type, which makes members pointless",
        ))
    }
}

impl Default for RedundantUnionMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantUnionMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains('|') {
            return;
        }
        for union in cx.nodes_of(UNION_TYPE) {
            let members: Vec<_> = union.children().collect();
            if let Some(top) = members
                .iter()
                .find(|m| matches!(crate::syntax::simple_type_name(**m), Some("any" | "unknown")))
            {
                cx.report(
                    *top,
                    format!(
                        "`{}` in a union absorbs every other member",
                        String::from_utf8_lossy(top.text())
                    ),
                )
                .emit();
                continue;
            }
            let has = |name: &[u8]| {
                members.iter().any(|m| crate::syntax::simple_type_name(*m).map(str::as_bytes) == Some(name))
            };
            for literal in members.iter().filter(|m| m.kind() == LITERAL_TYPE) {
                let first = literal.text().first().copied().unwrap_or(b' ');
                let primitive: &[u8] = match first {
                    b'"' | b'\'' | b'`' => b"string",
                    b'0'..=b'9' | b'-' => b"number",
                    b't' | b'f' => b"boolean",
                    _ => continue,
                };
                if has(primitive) {
                    cx.report(
                        *literal,
                        format!("this literal adds nothing next to `{}`", String::from_utf8_lossy(primitive)),
                    )
                    .emit();
                }
            }
        }
    }
}
