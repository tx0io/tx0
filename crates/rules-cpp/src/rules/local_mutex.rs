use tx0_cpp::kind::{COMPOUND_STMT, DECLARATION, INIT_DECLARATOR, LAMBDA_EXPR, NAME, NAME_REF, STATIC_KW};

use crate::cxx::{has_keyword, std_type};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// A mutex protects data only when the threads that touch the data lock the same mutex. A
/// non-static local mutex is new on every call; locking it excludes no other thread. Mutexes
/// that the function hands to lambdas or other calls are left alone.
pub(crate) struct LocalMutex(RuleInfo);

impl LocalMutex {
    pub(crate) fn new() -> Self {
        Self(info(
            "local-mutex",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a mutex is a local variable of the function that locks it, so each call locks its own mutex and nothing is protected",
        ))
    }
}

impl Default for LocalMutex {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LocalMutex {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("mutex") {
            return;
        }
        for declaration in cx.nodes_of(DECLARATION) {
            let Some(block) = declaration.parent().filter(|p| p.kind() == COMPOUND_STMT) else { continue };
            let specifiers = declaration.child(tx0_cpp::kind::SPECIFIERS);
            if has_keyword(specifiers, STATIC_KW)
                || std_type(cx, specifiers, &["mutex", "recursive_mutex", "shared_mutex", "timed_mutex"])
                    .is_none()
            {
                continue;
            }
            for init in declaration.children().filter(|c| c.kind() == INIT_DECLARATOR) {
                let Some(name) = init.first_child().filter(|d| d.kind() == NAME) else { continue };
                let uses: Vec<_> =
                    block.descendants().filter(|n| n.kind() == NAME_REF && n.text() == name.text()).collect();
                let lock_args = uses.iter().all(|u| {
                    let in_lambda =
                        u.ancestors().take_while(|a| a != &block).any(|a| a.kind() == LAMBDA_EXPR);
                    let wrapped = u.ancestors().take(4).any(|owner| {
                        let text = owner.text();
                        [b"lock_guard".as_slice(), b"unique_lock", b"scoped_lock", b"shared_lock"]
                            .iter()
                            .any(|w| text.windows(w.len()).any(|x| x == *w))
                    }) || u
                        .parent()
                        .and_then(tx0_syntax::SyntaxNode::parent)
                        .and_then(crate::cxx::MemberCall::of)
                        .is_some_and(|c| matches!(c.name, b"lock" | b"unlock"));
                    !in_lambda && wrapped
                });
                if uses.is_empty() || !lock_args {
                    continue;
                }
                let written = String::from_utf8_lossy(name.text());
                cx.report(
                    init,
                    format!("the mutex `{written}` is local, so every call locks a different one"),
                )
                .note("share one mutex between the threads, as a member or a `static`")
                .emit();
            }
        }
    }
}
