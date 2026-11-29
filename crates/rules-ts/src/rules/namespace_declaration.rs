use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{DECLARE_KW, GLOBAL_KW, MODULE_BLOCK, MODULE_DECL, NAME, STRING};

use super::{info, shape};

/// TypeScript namespaces predate ES modules, which now group code by file with imports and
/// exports that every tool understands. A namespace in a module adds a second, older way
/// of grouping, compiles to an object built at run time and is not supported by
/// compilers that only strip types.
///
/// Reported are `namespace` and `module` declarations with a body, except ambient ones
/// marked `declare`, `declare global` and modules named by a string, which describe code
/// elsewhere, and namespaces nested in such declarations.
pub(crate) struct NamespaceDeclaration(RuleInfo);

impl NamespaceDeclaration {
    pub(crate) fn new() -> Self {
        Self(info(
            "namespace-declaration",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a TypeScript namespace groups code that modules could hold",
        ))
    }
}

impl Default for NamespaceDeclaration {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NamespaceDeclaration {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[MODULE_DECL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        if cx.path().ends_with(".d.ts") {
            return;
        }
        for decl in cx.nodes_of(MODULE_DECL) {
            let ambient = |d: tx0_syntax::SyntaxNode<'_>| {
                d.child_token(DECLARE_KW).is_some()
                    || d.child_token(GLOBAL_KW).is_some()
                    || d.child_token(STRING).is_some()
            };
            if decl.child(MODULE_BLOCK).is_none()
                || ambient(decl)
                || decl.ancestors().any(|a| a.kind() == MODULE_DECL && ambient(a))
                || decl.parent().is_some_and(|p| p.kind() == MODULE_BLOCK)
            {
                continue;
            }
            let Some(name) = decl.child(NAME).and_then(tx0_syntax::SyntaxNode::first_token) else { continue };
            cx.report_span(
                shape::span_of(name),
                crate::symbol(decl),
                "this namespace groups code that a module could hold",
            )
            .emit();
        }
    }
}
