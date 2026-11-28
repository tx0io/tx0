use tx0_c::kind::{DECLARATION, INIT_DECLARATOR, NAME, POINTER_DECLARATOR};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::recovered;

/// `int* a, b;` declares `a` as a pointer and `b` as an `int`, though it reads as two
/// pointers. A declaration of its own for each kind avoids the misreading.
pub(crate) struct MixedDeclarators(RuleInfo);

impl MixedDeclarators {
    pub(crate) fn new() -> Self {
        Self(info(
            "mixed-declarators",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "one declaration declares pointers and non-pointers together",
        ))
    }
}

impl Default for MixedDeclarators {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MixedDeclarators {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[DECLARATION])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for declaration in cx.nodes_of(DECLARATION) {
            let declarators: Vec<_> = declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
                .collect();
            if declarators.len() < 2 || recovered(declaration) {
                continue;
            }
            let pointers = declarators.iter().filter(|d| d.kind() == POINTER_DECLARATOR).count();
            let plain = declarators.iter().filter(|d| d.kind() == NAME).count();
            if pointers == 0 || plain == 0 {
                continue;
            }
            cx.report(declaration, "this declaration declares pointers and non-pointers together")
                .note("declare pointers in a declaration of their own")
                .emit();
        }
    }
}
