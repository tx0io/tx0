use tx0_config::{Level, RuleInfo, Tier};
use tx0_php::kind::{ARG_LIST, BINARY_EXPR, NAME_EXPR, NAMED_ARG, PAREN_EXPR, PIPE};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{calls, literal_keyword, plain_name};

/// `LIBXML_NOENT` and `libxml_disable_entity_loader(false)`: substituting external
/// entities lets an XML document make the parser read local files or fetch URLs and put
/// their contents into the result. Documents from outside should be parsed without it.
pub(crate) struct XmlExternalEntities(RuleInfo);

impl XmlExternalEntities {
    pub(crate) fn new() -> Self {
        Self(info(
            "xml-external-entities",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-611"],
            "XML parsing is set to load external entities",
        ))
    }
}

/// Whether a flag is passed to a call, alone or combined with others by `|`, rather than
/// tested.
fn passed(flag: tx0_syntax::SyntaxNode<'_>) -> bool {
    let mut node = flag;
    while let Some(parent) = node.parent() {
        match parent.kind() {
            ARG_LIST | NAMED_ARG => return true,
            PAREN_EXPR => node = parent,
            BINARY_EXPR if parent.child_tokens().next().is_some_and(|t| t.kind() == PIPE) => node = parent,
            _ => return false,
        }
    }
    false
}

impl Rule for XmlExternalEntities {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for name in cx.nodes_of(NAME_EXPR) {
            if plain_name(name).as_deref() == Some("libxml_noent") && passed(name) {
                found.push((name, "`LIBXML_NOENT` substitutes external entities"));
            }
        }
        for call in calls(cx).filter(|c| c.name() == "libxml_disable_entity_loader") {
            if call.arg(0).and_then(literal_keyword) == Some(tx0_php::kind::FALSE_KW) {
                found.push((call.node, "this turns the loading of external entities on"));
            }
        }
        for (node, message) in found {
            cx.report(node, message)
                .note("a document can then make the parser read local files or fetch URLs")
                .emit();
        }
    }
}
