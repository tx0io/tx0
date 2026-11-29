use tx0_cpp::kind::{BREAK_STMT, FOR_RANGE_STMT, GOTO_STMT, LAMBDA_EXPR, RETURN_STMT, THROW_EXPR};

use crate::cxx::{MemberCall, text};
use crate::syntax::{same_tokens, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A range `for` keeps iterators into the container; `push_back`, `insert`, `erase`, `clear`
/// and the like may reallocate or unlink the element the loop stands on, which is undefined
/// behaviour. Loops that leave right after the change, with `break`, `return`, `throw` or
/// `goto`, are left alone.
pub(crate) struct ContainerChangedInRangeFor(RuleInfo);

impl ContainerChangedInRangeFor {
    pub(crate) fn new() -> Self {
        Self(info(
            "container-changed-in-range-for",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a range `for` adds or removes elements of the container it iterates, which invalidates its iterators",
        ))
    }
}

impl Default for ContainerChangedInRangeFor {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ContainerChangedInRangeFor {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        const CHANGING: [&[u8]; 14] = [
            b"push_back",
            b"emplace_back",
            b"push_front",
            b"emplace_front",
            b"insert",
            b"emplace",
            b"erase",
            b"clear",
            b"resize",
            b"reserve",
            b"pop_back",
            b"pop_front",
            b"assign",
            b"shrink_to_fit",
        ];
        for statement in cx.nodes_of(FOR_RANGE_STMT) {
            let children: Vec<_> = statement.children().collect();
            let [.., range, body] = children.as_slice() else { continue };
            let range = unparen(*range);
            if ![tx0_cpp::kind::NAME_REF, tx0_cpp::kind::FIELD_EXPR].contains(&range.kind()) {
                continue;
            }
            let leaves = body
                .descendants()
                .any(|n| [BREAK_STMT, RETURN_STMT, THROW_EXPR, GOTO_STMT].contains(&n.kind()));
            if leaves {
                continue;
            }
            let change = body.descendants().filter_map(MemberCall::of).find(|call| {
                CHANGING.contains(&call.name)
                    && same_tokens(unparen(call.object), range)
                    && !call.call.ancestors().take_while(|a| a != body).any(|a| a.kind() == LAMBDA_EXPR)
            });
            let Some(change) = change else { continue };
            let container = text(cx, range);
            let method = String::from_utf8_lossy(change.name);
            cx.report(change.call, format!("`{container}.{method}` changes the container the loop iterates"))
                .note("collect the changes and apply them after the loop, or iterate with indices or iterators that the change returns")
                .emit();
        }
    }
}
