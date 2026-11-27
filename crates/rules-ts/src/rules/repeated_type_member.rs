use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{INTERSECTION_TYPE, UNION_TYPE};

use super::info;
use crate::syntax::{recovered, same_tokens};

/// `string | number | string`, `Base & Named & Base`: a union or intersection that lists
/// the same type twice means the same with it once. The repetition is usually a copy
/// that was meant to be changed into another type.
///
/// Types are compared by their tokens, so `Array<T>` and `T[]` count as different.
pub(crate) struct RepeatedTypeMember(RuleInfo);

impl RepeatedTypeMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-type-member",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a union or intersection type lists the same type twice",
        ))
    }
}

impl Default for RepeatedTypeMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedTypeMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [UNION_TYPE, INTERSECTION_TYPE] {
            for ty in cx.nodes_of(kind) {
                if recovered(ty) {
                    continue;
                }
                let members: Vec<SyntaxNode<'_>> = ty.children().collect();
                for (i, member) in members.iter().enumerate() {
                    if members[..i].iter().any(|earlier| same_tokens(*earlier, *member)) {
                        let what = if kind == UNION_TYPE { "union" } else { "intersection" };
                        cx.report(*member, format!("`{}` is already in this {what}", cx.text_of(*member)))
                            .emit();
                    }
                }
            }
        }
    }
}
