use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ASSIGN_STMT, BLOCK, FOR_STMT, NAME, TUPLE_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{calls_named, method_call, only_argument};

use super::info;

/// The groups that `groupby` hands out share the underlying iterator; advancing to the next key
/// exhausts the previous group. Appending the group itself to a list or storing it in a dict
/// keeps an iterator that yields nothing later. `list(group)` keeps the items.
pub(crate) struct GroupbyGroupStored(RuleInfo);

impl GroupbyGroupStored {
    pub(crate) fn new() -> Self {
        Self(info(
            "groupby-group-stored",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a group iterator from `itertools.groupby` is stored for later, though it is emptied when the loop moves to the next group",
        ))
    }
}

impl Default for GroupbyGroupStored {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GroupbyGroupStored {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("groupby") {
            return;
        }
        let mut scopes = None;
        let calls: Vec<_> =
            calls_named(cx, &mut scopes, &["itertools.groupby"]).into_iter().map(|(c, _)| c).collect();
        for stmt in cx.nodes_of(FOR_STMT) {
            let mut parts = stmt.children();
            let (Some(target), Some(iterable)) = (parts.next(), parts.next()) else { continue };
            if !calls.contains(&iterable) || target.kind() != TUPLE_EXPR {
                continue;
            }
            let Some(group) = target.children().nth(1).filter(|g| g.kind() == NAME) else { continue };
            let Some(block) = stmt.child(BLOCK) else { continue };
            for node in block.descendants().filter(|n| n.kind() == NAME && n.text() == group.text()) {
                let Some(parent) = node.parent() else { continue };
                let stored_by_call = parent.kind() == tx0_python::kind::ARG_LIST
                    && parent
                        .parent()
                        .and_then(method_call)
                        .is_some_and(|(_, m)| matches!(m, b"append" | b"add" | b"insert"))
                    && parent.parent().and_then(only_argument) == Some(node);
                let stored_by_assignment = parent.kind() == ASSIGN_STMT
                    && parent.children().last() == Some(node)
                    && parent.first_child().is_some_and(|t| t.kind() != NAME);
                if stored_by_call || stored_by_assignment {
                    cx.report(node, "this group is empty once the loop moves on; store `list(...)` of it")
                        .emit();
                }
            }
        }
    }
}
