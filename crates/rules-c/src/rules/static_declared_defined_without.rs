use tx0_c::kind::{DECLARATION, FUNCTION_DEF, INIT_DECLARATOR, SPECIFIERS, STATIC_KW, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::types::declares_function;

/// `static int helper(void);` and later `int helper(void) { ... }`: the definition
/// inherits internal linkage from the declaration, but a reader of the definition alone
/// takes the function for one other files can call.
pub(crate) struct StaticDeclaredDefinedWithout(RuleInfo);

impl StaticDeclaredDefinedWithout {
    pub(crate) fn new() -> Self {
        Self(info(
            "static-declared-defined-without",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a function declared `static` is defined later without `static`, which keeps it internal but reads as external",
        ))
    }
}

impl Default for StaticDeclaredDefinedWithout {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StaticDeclaredDefinedWithout {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut statics: Vec<&[u8]> = Vec::new();
        for declaration in
            cx.nodes_of(DECLARATION).filter(|d| d.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT))
        {
            if declaration.child(SPECIFIERS).is_none_or(|s| s.child_token(STATIC_KW).is_none()) {
                continue;
            }
            for declarator in declaration
                .children()
                .filter(|c| c.kind() == INIT_DECLARATOR)
                .filter_map(tx0_syntax::SyntaxNode::first_child)
            {
                if declares_function(declarator)
                    && let Some(name) = crate::syntax::declarator_name(declarator)
                {
                    statics.push(name.text());
                }
            }
        }
        if statics.is_empty() {
            return;
        }
        let found: Vec<_> = cx
            .nodes_of(FUNCTION_DEF)
            .filter(|d| d.child(SPECIFIERS).is_none_or(|s| s.child_token(STATIC_KW).is_none()))
            .collect();
        for def in found {
            let Some((name, node)) = super::defined_name(def) else { continue };
            if !statics.contains(&name.as_bytes()) {
                continue;
            }
            cx.report(node, format!("`{name}` is declared `static` but defined without it")).emit();
        }
    }
}
