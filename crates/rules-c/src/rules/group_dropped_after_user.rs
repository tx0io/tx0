use tx0_c::kind::COMPOUND_STMT;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::{as_written, info, library_function};
use crate::facts::{Calls, constant, function_of};
use crate::scope::Scopes;

/// `setuid(user); setgid(group);`: once the user id is no longer root, the process may not
/// change its group ids any more, so the second call fails and the process keeps the
/// group of root. Groups are dropped first, then the user.
///
/// In one function, a call of `setgid`, `setregid`, `setresgid`, `setgroups` or
/// `initgroups` must come after a call of `setuid`, `setreuid` or `setresuid` whose
/// argument is not the literal 0, which would take root back rather than drop it, nor -1,
/// which leaves that id as it is. A group call whose own statement goes on to drop the
/// user, as `setgroups(...) || setresgid(...) || setresuid(...)`, is in the right order and
/// is not reported, whatever ran before it on another path.
pub(crate) struct GroupDroppedAfterUser(RuleInfo);

impl GroupDroppedAfterUser {
    pub(crate) fn new() -> Self {
        Self(info(
            "group-dropped-after-user",
            Tier::Default,
            Level::Warning,
            &["security", "cwe-696"],
            "group privileges are dropped after the user id, when the process may no longer change them",
        ))
    }
}

impl Default for GroupDroppedAfterUser {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for GroupDroppedAfterUser {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let users = Calls::named(cx, &[b"setuid", b"setreuid", b"setresuid"]);
        if users.is_empty() {
            return;
        }
        let groups = Calls::named(cx, &[b"setgid", b"setregid", b"setresgid", b"setgroups", b"initgroups"]);
        for group in groups {
            if !library_function(&scopes, group.name()) {
                continue;
            }
            let function = function_of(group.node);
            let before = users.iter().find(|user| {
                user.node.text_range().end <= group.node.text_range().start
                    && function_of(user.node) == function
                    && function.is_some()
                    && library_function(&scopes, user.name())
                    && user.arguments().is_some_and(|a| {
                        !a.is_empty() && a.iter().all(|x| constant(*x) != Some(0) && constant(*x) != Some(-1))
                    })
            });
            // `setgroups(...) || setresgid(...) || setresuid(...)`: the statement drops the
            // groups first and then the user, in the right order, whatever ran before it on
            // another path.
            let statement = statement_of(group.node);
            if users.iter().any(|user| {
                user.node.text_range().start >= group.node.text_range().end
                    && statement.is_some_and(|s| user.node.ancestors().any(|a| a == s))
            }) {
                continue;
            }
            let Some(user) = before else { continue };
            if !as_written(&scopes, group.node) {
                continue;
            }
            let (g, u) = (String::from_utf8_lossy(group.name()), String::from_utf8_lossy(user.name()));
            cx.report(
                group.callee,
                format!("`{g}` comes after `{u}`, which already gave up the right to change groups"),
            )
            .label(user.node, "the user id is dropped here")
            .note("drop the group ids first, then the user id")
            .emit();
        }
    }
}

/// The statement a node is part of: the child of the nearest enclosing block.
fn statement_of(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    std::iter::once(node)
        .chain(node.ancestors())
        .find(|n| n.parent().is_some_and(|p| p.kind() == COMPOUND_STMT))
}
