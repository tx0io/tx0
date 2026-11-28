use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{
    BLOCK, BREAK_STMT, DECLARATOR, FOR_INIT, FOR_STMT, FOR_UPDATE, LOCAL_VAR_DECL, RETURN_STMT, THROW_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::{changes, local_var};
use super::info;
use super::loop_condition_never_changes::condition;
use crate::scope::Scopes;
use crate::syntax::{Call, operation, recovered, same_tokens, unparen};

/// `for (int i = 0; i < list.size(); i++) { if (bad(list.get(i))) list.remove(i); }` skips
/// an element after every removal: `remove(i)` shifts the following elements down by one,
/// and `i++` then steps over the one that moved into place `i`. The loop needs `i--`
/// after the removal, a descending loop, an iterator's `remove`, or `removeIf`, as the
/// `List.remove(int)` documentation implies.
///
/// Reported is `list.remove(i)` inside a `for` loop that counts `i` up by one while
/// `i < list.size()`, when the body does not change `i` and the removal is not followed in
/// its block by `break`, `return` or `throw`, or by `add(i, x)` or `set`, which put an
/// element back.
pub(crate) struct RemoveInAscendingLoop(RuleInfo);

impl RemoveInAscendingLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-removal-skips-element",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "elements are removed by index in a loop counting up, so the element after each removed one is skipped",
        ))
    }
}

impl Default for RemoveInAscendingLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemoveInAscendingLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[FOR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for stmt in cx.nodes_of(FOR_STMT) {
            let Some(declarator) = counter(stmt) else { continue };
            let Some(test) = condition(stmt).and_then(|c| operation(unparen(c))) else { continue };
            if test.operator != "<" {
                continue;
            }
            let Some(counter) = local_var(&scopes, test.left).filter(|v| v.node == declarator) else {
                continue;
            };
            let Some(size) = Call::of(unparen(test.right)).filter(|c| c.named("size") && c.arg_count() == 0)
            else {
                continue;
            };
            let Some(list) = size.receiver else { continue };
            let Some(body) = stmt.children().last() else { continue };
            if changes(&scopes, body, counter) || recovered(stmt) {
                continue;
            }
            for call in body.descendants() {
                let Some(remove) = Call::of(call) else { continue };
                if !remove.named("remove") || remove.arg_count() != 1 {
                    continue;
                }
                let index = remove.arguments().next().is_some_and(|a| local_var(&scopes, a) == Some(counter));
                if !index || !remove.receiver.is_some_and(|r| same_tokens(r, list)) || exits_after(call) {
                    continue;
                }
                found.push(call);
            }
        }
        for call in found {
            cx.report(
                call,
                "after this removal the next element moves to the current index, which the loop then skips",
            )
            .emit();
        }
    }
}

/// The declarator of the counter a `for` loop declares and counts up by one.
fn counter(stmt: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let decl = stmt.child(FOR_INIT)?.child(LOCAL_VAR_DECL)?;
    let declarator = decl.children().find(|c| c.kind() == DECLARATOR)?;
    let update = stmt.child(FOR_UPDATE)?;
    let [step] = update.children().collect::<Vec<_>>()[..] else { return None };
    let text: String = step.tokens().map(|t| String::from_utf8_lossy(t.text()).into_owned()).collect();
    let name = String::from_utf8_lossy(crate::decl::name(declarator)?).into_owned();
    let up = [format!("{name}++"), format!("++{name}"), format!("{name}+=1")];
    if !up.contains(&text) {
        return None;
    }
    Some(declarator)
}

/// Whether the statement holding a call is followed in its block by `break`, `return` or
/// `throw`, or by a call that puts an element back at an index, or is one of these itself.
fn exits_after(call: SyntaxNode<'_>) -> bool {
    let Some(stmt) = call.ancestors().find(|a| a.parent().is_some_and(|p| p.kind() == BLOCK)) else {
        return false;
    };
    let exit = |n: SyntaxNode<'_>| {
        [BREAK_STMT, RETURN_STMT, THROW_STMT].contains(&n.kind())
            || (n.kind() == tx0_java::kind::EXPR_STMT
                && n.first_child()
                    .and_then(Call::of)
                    .is_some_and(|c| (c.named("add") && c.arg_count() == 2) || c.named("set")))
    };
    let mut next = Some(stmt);
    while let Some(n) = next {
        if exit(n) {
            return true;
        }
        next = n.next_sibling();
    }
    false
}
