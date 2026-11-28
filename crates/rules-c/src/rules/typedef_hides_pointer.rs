use tx0_c::kind::{DECLARATION, INIT_DECLARATOR, SPECIFIERS, TYPEDEF_KW};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::{Derived, derivations};

/// `typedef struct node *node_ref;`: the name hides that values of the type are
/// pointers, so `const node_ref` makes the pointer constant rather than the node, and
/// copies and frees are hard to see. Typedefs of function pointers are left alone.
pub(crate) struct TypedefHidesPointer(RuleInfo);

impl TypedefHidesPointer {
    pub(crate) fn new() -> Self {
        Self(info(
            "typedef-hides-pointer",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `typedef` names a pointer to an object type, hiding the pointer",
        ))
    }
}

impl Default for TypedefHidesPointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for TypedefHidesPointer {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(DECLARATION)
            .filter(|d| d.child(SPECIFIERS).is_some_and(|s| s.child_token(TYPEDEF_KW).is_some()))
            .collect();
        for declaration in found {
            for declarator in declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
            {
                let Some(steps) = derivations(declarator) else { continue };
                if steps.first().is_none_or(|s| !matches!(s, Derived::Pointer { .. }))
                    || steps.contains(&Derived::Function)
                {
                    continue;
                }
                let Some(name) = crate::syntax::declarator_name(declarator) else { continue };
                let shown = crate::facts::name_of(name);
                cx.report(declarator, format!("the type `{shown}` hides that it is a pointer")).emit();
            }
        }
    }
}
