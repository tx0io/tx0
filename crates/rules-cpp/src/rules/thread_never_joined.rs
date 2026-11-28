use tx0_cpp::kind::{COMPOUND_STMT, DECLARATION, INIT_DECLARATOR, NAME, NAME_REF};

use crate::cxx::{MemberCall, std_type};
use crate::facts::name_of;
use crate::scope::{DeclKind, Scopes};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Destroying a `std::thread` that is still joinable calls `std::terminate`. A thread object
/// that the function never joins, detaches, moves or hands to anything else is destroyed so
/// at the end of its scope. `std::jthread` joins by itself.
pub(crate) struct ThreadNeverJoined(RuleInfo);

impl ThreadNeverJoined {
    pub(crate) fn new() -> Self {
        Self(info(
            "thread-never-joined",
            Tier::Default,
            Level::Error,
            &["bug", "concurrency"],
            "a local `std::thread` is neither joined nor detached, and its destructor ends the program",
        ))
    }
}

impl Default for ThreadNeverJoined {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThreadNeverJoined {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("thread") {
            return;
        }
        let scopes = Scopes::of(cx);
        for declaration in cx.nodes_of(DECLARATION) {
            if declaration.parent().is_none_or(|p| p.kind() != COMPOUND_STMT)
                || std_type(cx, declaration.child(tx0_cpp::kind::SPECIFIERS), &["thread"]).is_none()
            {
                continue;
            }
            let Some(block) = declaration.parent() else { continue };
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                if init.first_child().is_none_or(|d| d.kind() != NAME) || init.children().count() < 2 {
                    continue;
                }
                let Some(token) = init.first_child().and_then(tx0_syntax::SyntaxNode::first_token) else {
                    continue;
                };
                let uses: Vec<_> = block
                    .descendants()
                    .filter(|n| n.kind() == NAME_REF && n.text() == token.text())
                    .collect();
                let Some(decl) = uses.iter().find_map(|u| scopes.decl_of(*u).filter(|d| d.node == init))
                else {
                    // Never used again: certainly not joined.
                    if uses.is_empty() && !block.descendants().any(|n| n.kind() == tx0_cpp::kind::MACRO_STMT)
                    {
                        cx.report(
                            init,
                            format!("the thread `{}` is never joined or detached", name_of(token)),
                        )
                        .note(
                            "call `join()` or `detach()` before it goes out of scope, or use `std::jthread`",
                        )
                        .emit();
                    }
                    continue;
                };
                if decl.kind != DeclKind::Local {
                    continue;
                }
                // Any use other than asking about the thread may join, detach or move it.
                let only_queries = uses.iter().filter(|u| scopes.decl_of(**u) == Some(decl)).all(|u| {
                    u.parent()
                        .and_then(tx0_syntax::SyntaxNode::parent)
                        .and_then(MemberCall::of)
                        .is_some_and(|c| matches!(c.name, b"joinable" | b"get_id" | b"native_handle"))
                });
                if !only_queries {
                    continue;
                }
                cx.report(init, format!("the thread `{}` is never joined or detached", name_of(token)))
                    .note("call `join()` or `detach()` before it goes out of scope, or use `std::jthread`")
                    .emit();
            }
        }
    }
}
