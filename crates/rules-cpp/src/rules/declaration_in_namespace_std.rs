use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{
    DECLARATION_LIST, NAME, NAMESPACE_DEF, TEMPLATE_DECL, TEMPLATE_PARAM_LIST, TRANSLATION_UNIT,
};
use tx0_rule::{Context, Rule};

use super::info;

/// Adding declarations or definitions to namespace `std` is undefined behaviour; the standard
/// allows only explicit specializations of its templates for user types, as
/// `template <> struct std::hash<Key>`. Functions and variables of one's own belong in one's
/// own namespace, where argument-dependent lookup finds them.
pub(crate) struct DeclarationInNamespaceStd(RuleInfo);

impl DeclarationInNamespaceStd {
    pub(crate) fn new() -> Self {
        Self(info(
            "declaration-in-namespace-std",
            Tier::Recommended,
            Level::Error,
            &["bug"],
            "a file declares something new in namespace `std`, which the standard makes undefined behaviour",
        ))
    }
}

impl Default for DeclarationInNamespaceStd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeclarationInNamespaceStd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("namespace std") {
            return;
        }
        for namespace in cx.nodes_of(NAMESPACE_DEF) {
            let named_std = namespace.child(NAME).is_some_and(|n| n.text() == b"std");
            let top = namespace.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT);
            let Some(list) = namespace.child(DECLARATION_LIST) else { continue };
            if !named_std || !top {
                continue;
            }
            // Full specializations, `template <>`, and partial specializations of class
            // templates, whose name has template arguments, are allowed for user types.
            let specialization = |item: &tx0_syntax::SyntaxNode<'_>| {
                item.kind() == TEMPLATE_DECL
                    && (item.child(TEMPLATE_PARAM_LIST).is_some_and(|p| p.children().next().is_none())
                        || item
                            .children()
                            .filter(|c| c.kind() == tx0_cpp::kind::DECLARATION)
                            .filter_map(|d| d.child(tx0_cpp::kind::SPECIFIERS))
                            .filter_map(|s| s.child(tx0_cpp::kind::CLASS_SPEC))
                            .any(|c| c.child(tx0_cpp::kind::TEMPLATE_ID).is_some()))
            };
            let offending = list.children().find(|item| !specialization(item) && !allowed(*item));
            let Some(item) = offending else { continue };
            cx.report(item, "this adds a declaration to namespace `std`")
                .note("only specializations of standard templates for your own types may be added; declare the rest in your namespace")
                .emit();
        }
    }
}

/// Items that add nothing to the namespace, or whose meaning the file does not show:
/// directives, using declarations, macro uses and declarations without a type, which are
/// macro uses as well.
fn allowed(item: tx0_syntax::SyntaxNode<'_>) -> bool {
    let kind = item.kind();
    crate::syntax::is_directive(kind)
        || [
            tx0_cpp::kind::USING_DECL,
            tx0_cpp::kind::MACRO_INVOCATION,
            tx0_cpp::kind::MACRO_STMT,
            tx0_syntax::SyntaxKind::ERROR,
        ]
        .contains(&kind)
        || (kind == tx0_cpp::kind::DECLARATION && item.child(tx0_cpp::kind::SPECIFIERS).is_none())
}
