use tx0_c::kind::{DECLARATION, INIT_DECLARATOR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `extern int errno;`: the standard leaves undefined a program that declares `errno`
/// itself; in threaded C libraries `errno` is a macro for a per-thread location, so the
/// declaration either fails to compile or names a different variable that is never set.
/// `#include <errno.h>` declares it correctly.
///
/// Only declarations at file scope or with `extern` count, in files that include a header
/// of the C library; freestanding code may use the name for its own variables.
pub(crate) struct ErrnoDeclaredByHand(RuleInfo);

impl ErrnoDeclaredByHand {
    pub(crate) fn new() -> Self {
        Self(info(
            "errno-declared-by-hand",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`errno` is declared in the program, though the C library defines it, usually as a macro for a per-thread value",
        ))
    }
}

impl Default for ErrnoDeclaredByHand {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ErrnoDeclaredByHand {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("errno") {
            return;
        }
        // Freestanding code, such as a kernel, has no C library and may use the name.
        let hosted = cx.nodes_of(tx0_c::kind::INCLUDE_DIRECTIVE).any(|d| {
            let text = cx.text_of(d);
            ["<errno.h>", "<stdio.h>", "<stdlib.h>", "<string.h>", "<unistd.h>"]
                .iter()
                .any(|h| text.contains(h))
        });
        // A fallback for systems whose headers do not define it.
        let guarded = cx.text().contains("#ifndef errno")
            || cx.text().contains("defined(errno)")
            || cx.text().contains("defined errno");
        if !hosted || guarded {
            return;
        }
        let found: Vec<_> = cx
            .nodes_of(DECLARATION)
            .flat_map(|d| d.children().filter(|c| c.kind() == INIT_DECLARATOR).collect::<Vec<_>>())
            .filter_map(tx0_syntax::SyntaxNode::first_child)
            .filter(|declarator| declarator.kind() == tx0_c::kind::NAME && declarator.text() == b"errno")
            .filter(|declarator| {
                declarator.ancestors().find(|a| a.kind() == DECLARATION).is_some_and(|d| {
                    d.parent().is_some_and(|p| p.kind() == tx0_c::kind::TRANSLATION_UNIT)
                        || d.child(tx0_c::kind::SPECIFIERS)
                            .is_some_and(|s| s.child_token(tx0_c::kind::EXTERN_KW).is_some())
                })
            })
            .collect();
        for declarator in found {
            cx.report(declarator, "`errno` is declared here, though the C library defines it")
                .note("include <errno.h> instead")
                .emit();
        }
    }
}
