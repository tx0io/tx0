use tx0_c::kind::{FIELD_DECLARATOR, INIT_DECLARATOR, PARAM};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::types::{Derived, derivations};

/// `char ***table`: three levels of indirection are hard to follow and to allocate and
/// free correctly; a struct or a typedef for an inner level names what each level is.
pub(crate) struct DeepPointerNesting(RuleInfo);

impl DeepPointerNesting {
    pub(crate) fn new() -> Self {
        Self(info(
            "deep-pointer-nesting",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a declaration has more than two levels of pointers",
        ))
    }
}

impl Default for DeepPointerNesting {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeepPointerNesting {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<SyntaxNode<'_>> = Vec::new();
        for kind in [INIT_DECLARATOR, PARAM, FIELD_DECLARATOR] {
            for node in cx.nodes_of(kind) {
                let Some(declarator) =
                    node.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
                else {
                    continue;
                };
                let Some(steps) = derivations(declarator) else { continue };
                let mut run = 0;
                let mut deepest = 0;
                for step in steps {
                    if matches!(step, Derived::Pointer { .. }) {
                        run += 1;
                        deepest = deepest.max(run);
                    } else {
                        run = 0;
                    }
                }
                if deepest > 2 {
                    found.push(declarator);
                }
            }
        }
        found.sort_by_key(|d| d.text_range().start);
        for declarator in found {
            let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
            let shown = crate::facts::name_of(name);
            cx.report(declarator, format!("`{shown}` has more than two levels of pointers")).emit();
        }
    }
}
