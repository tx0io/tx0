use tx0_c::kind::{FIELD_DECLARATOR, INIT_DECLARATOR, PARAM};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;

/// `int new;` or `struct node *class;`: the names are valid C but keywords of C++, so the
/// code cannot be compiled as C++, and a header that uses them cannot be included from
/// C++ code at all.
pub(crate) struct CplusplusKeywordAsName(RuleInfo);

impl CplusplusKeywordAsName {
    pub(crate) fn new() -> Self {
        Self(info(
            "cplusplus-keyword-as-name",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a variable, parameter, field or function is named with a keyword of C++",
        ))
    }
}

impl Default for CplusplusKeywordAsName {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CplusplusKeywordAsName {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let text = cx.text();
        if !WORDS.iter().any(|w| text.contains(w)) {
            return;
        }
        let mut found: Vec<SyntaxNode<'_>> = Vec::new();
        for kind in [INIT_DECLARATOR, PARAM, FIELD_DECLARATOR] {
            for node in cx.nodes_of(kind) {
                let Some(declarator) =
                    node.children().find(|c| crate::syntax::DECLARATORS.contains(&c.kind()))
                else {
                    continue;
                };
                let Some(name) = crate::syntax::declarator_name_node(declarator) else { continue };
                if WORDS.iter().any(|w| name.text() == w.as_bytes()) {
                    found.push(name);
                }
            }
        }
        found.sort_by_key(|n| n.text_range().start);
        for name in found {
            let shown = String::from_utf8_lossy(name.text()).into_owned();
            cx.report(name, format!("`{shown}` is a keyword of C++")).emit();
        }
    }
}

const WORDS: &[&str] = &[
    "class",
    "new",
    "delete",
    "this",
    "template",
    "typename",
    "namespace",
    "private",
    "public",
    "protected",
    "virtual",
    "friend",
    "operator",
    "throw",
    "try",
    "catch",
    "mutable",
    "explicit",
    "export",
    "using",
];
