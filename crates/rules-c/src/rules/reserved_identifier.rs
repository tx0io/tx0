use tx0_c::kind::{DEFINE_DIRECTIVE, FUNCTION_DEF, INIT_DECLARATOR, NAME, TRANSLATION_UNIT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{DECLARATORS, declarator_name_node};

/// `#define __MY_HEADER_H` or `int _Count;`: identifiers that start with two underscores,
/// or with an underscore and a capital letter, are reserved for the compiler and the C
/// library everywhere, so a program that declares one may clash with them, now or in a
/// later version.
///
/// Macros and declarations at the top level of a file count, and functions defined there.
pub(crate) struct ReservedIdentifier(RuleInfo);

impl ReservedIdentifier {
    pub(crate) fn new() -> Self {
        Self(info(
            "reserved-identifier",
            Tier::Strict,
            Level::Warning,
            &["maintainability", "cwe-710"],
            "a name that starts with two underscores or an underscore and a capital letter is declared",
        ))
    }
}

impl Default for ReservedIdentifier {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReservedIdentifier {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut names: Vec<SyntaxNode<'_>> =
            cx.nodes_of(DEFINE_DIRECTIVE).filter_map(|d| d.child(NAME)).collect();
        for def in cx.nodes_of(FUNCTION_DEF) {
            if def.parent().is_some_and(|p| p.kind() == TRANSLATION_UNIT) {
                names.extend(
                    def.children().find(|c| DECLARATORS.contains(&c.kind())).and_then(declarator_name_node),
                );
            }
        }
        for init in cx.nodes_of(INIT_DECLARATOR) {
            let top =
                init.parent().and_then(SyntaxNode::parent).is_some_and(|p| p.kind() == TRANSLATION_UNIT);
            if top {
                names.extend(init.first_child().and_then(declarator_name_node));
            }
        }
        names.sort_by_key(|n| n.id());
        for name in names {
            let text = name.text();
            let reserved = text.starts_with(b"__")
                || (text.len() > 1 && text[0] == b'_' && text[1].is_ascii_uppercase());
            if !reserved {
                continue;
            }
            let shown = String::from_utf8_lossy(text).into_owned();
            cx.report(name, format!("`{shown}` is a name reserved for the compiler and the C library"))
                .emit();
        }
    }
}
