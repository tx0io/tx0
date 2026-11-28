use tx0_c::kind::{DEFINE_DIRECTIVE, NAME, UNDEF_DIRECTIVE};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::directives::{Define, Directives};
use crate::syntax::same_tokens;

/// `#define TIMEOUT 30` and further down `#define TIMEOUT 60`: redefining a macro with a
/// different body without an `#undef` between breaks a constraint of the standard;
/// compilers warn and keep the last one, so code between the two reads one value and
/// code after them the other.
///
/// The two definitions must be able to take effect together, not in different branches
/// of a conditional directive, with no `#undef` of the name between them and no
/// `#include`, since included files often remove the macros they use. A definition in a
/// group whose condition tests the macro itself, as `#ifndef NAME` does, is a default and
/// is left alone.
pub(crate) struct MacroRedefined(RuleInfo);

impl MacroRedefined {
    pub(crate) fn new() -> Self {
        Self(info(
            "macro-redefined",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a macro is defined a second time with another body while the first definition is in force",
        ))
    }
}

impl Default for MacroRedefined {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MacroRedefined {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.nodes_of(DEFINE_DIRECTIVE).nth(1).is_none() {
            return;
        }
        let directives = Directives::of(cx);
        let tree = cx.tree();
        // The definitions and removals, with their index among the directives, by name.
        let mut events: Vec<(&[u8], usize)> = Vec::new();
        for (index, id) in directives.all.iter().enumerate() {
            let node = tree.node(*id);
            if (node.kind() == DEFINE_DIRECTIVE || node.kind() == UNDEF_DIRECTIVE)
                && let Some(name) = node.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token)
            {
                events.push((name.text(), index));
            }
        }
        events.sort();
        let mut found = Vec::new();
        for group in events.chunk_by(|a, b| a.0 == b.0) {
            for (k, &(_, later)) in group.iter().enumerate().skip(1) {
                let later_node = tree.node(directives.all[later]);
                let Some(second) = Define::of(later_node) else { continue };
                // The nearest earlier event that can take effect together with this one.
                let Some(&(_, earlier)) =
                    group[..k].iter().rev().find(|(_, e)| directives.together(*e, later))
                else {
                    continue;
                };
                let Some(first) = Define::of(tree.node(directives.all[earlier])) else { continue };
                // `#ifndef NAME` around one of them makes it a default for the other.
                let guarded = [earlier, later].into_iter().any(|i| {
                    directives.enclosing(i).any(|open| {
                        let node = tree.node(directives.all[open]);
                        let word = crate::directives::word(node);
                        (word == b"ifndef" || word == b"if")
                            && node.tokens().skip(2).any(|t| t.text() == second.name.text())
                    })
                });
                if guarded {
                    continue;
                }
                let same_params = match (first.params, second.params) {
                    (None, None) => true,
                    (Some(a), Some(b)) => same_tokens(a, b),
                    _ => false,
                };
                let same_body = match (first.body, second.body) {
                    (None, None) => true,
                    (Some(a), Some(b)) => same_tokens(a, b),
                    (Some(a), None) | (None, Some(a)) => a.tokens().all(|t| t.text().is_empty()),
                };
                let included = directives.all[earlier + 1..later]
                    .iter()
                    .any(|id| tree.node(*id).kind() == tx0_c::kind::INCLUDE_DIRECTIVE);
                if (!same_params || !same_body) && !included {
                    found.push((second, first));
                }
            }
        }
        found.sort_by_key(|(d, _)| d.node.text_range().start);
        for (second, first) in found {
            let name = String::from_utf8_lossy(second.name.text()).into_owned();
            cx.report(second.node, format!("`{name}` is defined again with another body"))
                .label(first.node, "first defined here")
                .emit();
        }
    }
}
