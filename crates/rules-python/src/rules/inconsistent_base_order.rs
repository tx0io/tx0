use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{ARG_LIST, CLASS_DEF, IDENT, KEYWORD_ARG, NAME};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// In `class C(Base, Derived)` where `Derived` extends `Base`, method resolution would have to
/// put `Base` both before and after `Derived`, so defining the class fails with "Cannot create
/// a consistent method resolution order". The subclass goes first. Checked are bases defined
/// in the same file, and `object` listed before another base.
pub(crate) struct InconsistentBaseOrder(RuleInfo);

impl InconsistentBaseOrder {
    pub(crate) fn new() -> Self {
        Self(info(
            "inconsistent-base-order",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a class lists a base before one of its own subclasses, so Python cannot order the bases and raises `TypeError`",
        ))
    }
}

impl Default for InconsistentBaseOrder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InconsistentBaseOrder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let classes: Vec<SyntaxNode<'_>> = cx.nodes_of(CLASS_DEF).collect();
        for class in &classes {
            let Some(list) = class.child(ARG_LIST) else { continue };
            let bases: Vec<SyntaxNode<'_>> = list.children().filter(|b| b.kind() != KEYWORD_ARG).collect();
            for (at, base) in bases.iter().enumerate() {
                if base.kind() != NAME {
                    continue;
                }
                let later = &bases[at + 1..];
                let conflict = if base.text() == b"object" {
                    !later.is_empty()
                } else {
                    later.iter().any(|other| {
                        derives(&classes, other.text(), base.text(), class.text_range().start, 0)
                    })
                };
                if conflict {
                    cx.report(*base, "a later base derives from this one, so the bases cannot be ordered")
                        .emit();
                    break;
                }
            }
        }
    }
}

/// Whether the class named `sub`, defined in the file, derives from the class named `sup`.
fn derives(classes: &[SyntaxNode<'_>], sub: &[u8], sup: &[u8], before: u32, depth: usize) -> bool {
    if depth > 20 {
        return false;
    }
    // The definition that the name refers to where the class is defined: the last one
    // before it, if the file defines the name only once.
    let defs: Vec<_> =
        classes.iter().filter(|c| c.child_token(IDENT).is_some_and(|t| t.text() == sub)).collect();
    let [def] = defs.as_slice() else { return false };
    if def.text_range().start >= before {
        return false;
    }
    def.child(ARG_LIST).is_some_and(|list| {
        list.children()
            .filter(|b| b.kind() == NAME)
            .any(|b| b.text() == sup || derives(classes, b.text(), sup, before, depth + 1))
    })
}
